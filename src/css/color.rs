pub fn parse_color_alpha(input: &str) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();

    if let Some(hex) = text.strip_prefix('#') {
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            4 | 8 => u32::from_str_radix(&hex[hex.len() - 2..], 16)
                .ok()
                .map(|value| value as f32 / 255.0),
            _ => Some(1.0),
        };
    }

    if !text.contains('(') {
        return named_color(&text).map(|_| 1.0);
    }

    let (_, alpha) = split_color_channels(text.split_once('(')?.1.strip_suffix(')')?)?;
    let Some(alpha) = alpha else {
        return Some(1.0);
    };
    if let Some(percent) = alpha.trim().strip_suffix('%') {
        percent
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| (value / 100.0).clamp(0.0, 1.0))
    } else {
        alpha
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| value.clamp(0.0, 1.0))
    }
}

pub fn parse_color(input: &str) -> Option<[f32; 3]> {
    let text = input.trim().to_ascii_lowercase();

    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex_color(hex);
    }

    if !text.contains('(') {
        return named_color(&text);
    }

    let (name, arguments) = text.split_once('(')?;
    let arguments = arguments.strip_suffix(')')?;

    match name.trim() {
        "rgb" | "rgba" => parse_rgb_color(arguments),
        "hsl" | "hsla" => parse_hsl_color(arguments),
        "cmyk" => parse_cmyk_color(arguments),
        _ => None,
    }
}

fn parse_hex_color(hex: &str) -> Option<[f32; 3]> {
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let digits = match hex.len() {
        3 | 4 => hex.chars().take(3).flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => hex[..6].to_string(),
        _ => return None,
    };
    let value = u32::from_str_radix(&digits, 16).ok()?;

    Some([
        ((value >> 16) & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        (value & 0xff) as f32 / 255.0,
    ])
}

fn split_color_channels(input: &str) -> Option<(Vec<String>, Option<String>)> {
    let input = input.trim();

    if input.contains(',') {
        let parts = input.split(',').map(str::trim).collect::<Vec<_>>();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let channels = parts[..3].iter().map(|part| (*part).to_string()).collect();
        let alpha = parts.get(3).map(|part| (*part).to_string());
        return Some((channels, alpha));
    }

    let (values, alpha) = match input.split_once('/') {
        Some((values, alpha)) => (values, Some(alpha.trim().to_string())),
        None => (input, None),
    };
    let channels = values
        .split_whitespace()
        .map(str::to_string)
        .collect::<Vec<_>>();
    (channels.len() == 3).then_some((channels, alpha))
}

fn parse_byte_channel(token: &str) -> Option<f32> {
    let value = if let Some(percent) = token.trim().strip_suffix('%') {
        percent.trim().parse::<f32>().ok()? * 2.55
    } else {
        token.trim().parse::<f32>().ok()?
    };

    Some(value.clamp(0.0, 255.0) / 255.0)
}

fn parse_fraction(token: &str) -> Option<f32> {
    let value = token.trim().trim_end_matches('%').parse::<f32>().ok()?;
    let fraction = if token.contains('%') || value > 1.0 {
        value / 100.0
    } else {
        value
    };

    Some(fraction.clamp(0.0, 1.0))
}

fn parse_rgb_color(input: &str) -> Option<[f32; 3]> {
    let (channels, _alpha) = split_color_channels(input)?;
    let mut rgb = [0.0; 3];
    for (slot, channel) in rgb.iter_mut().zip(channels) {
        *slot = parse_byte_channel(&channel)?;
    }

    Some(rgb)
}

fn parse_hsl_color(input: &str) -> Option<[f32; 3]> {
    let (channels, _alpha) = split_color_channels(input)?;
    let hue = channels[0]
        .trim()
        .trim_end_matches("deg")
        .parse::<f32>()
        .ok()?
        .rem_euclid(360.0);
    let saturation = parse_fraction(&channels[1])?;
    let lightness = parse_fraction(&channels[2])?;

    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let match_value = lightness - chroma / 2.0;
    let (red, green, blue) = match (hue / 60.0) as u32 % 6 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };

    Some([
        (red + match_value).clamp(0.0, 1.0),
        (green + match_value).clamp(0.0, 1.0),
        (blue + match_value).clamp(0.0, 1.0),
    ])
}

fn parse_cmyk_color(input: &str) -> Option<[f32; 3]> {
    let parts = input.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 4 {
        return None;
    }

    let mut values = [0.0; 4];
    for (slot, part) in values.iter_mut().zip(parts) {
        *slot = parse_fraction(part)?;
    }
    let key = values[3];

    Some([
        (1.0 - values[0]) * (1.0 - key),
        (1.0 - values[1]) * (1.0 - key),
        (1.0 - values[2]) * (1.0 - key),
    ])
}

fn named_color(name: &str) -> Option<[f32; 3]> {
    let hex = match name {
        "aliceblue" => "f0f8ff",
        "antiquewhite" => "faebd7",
        "aqua" => "00ffff",
        "aquamarine" => "7fffd4",
        "azure" => "f0ffff",
        "beige" => "f5f5dc",
        "bisque" => "ffe4c4",
        "black" => "000000",
        "blanchedalmond" => "ffebcd",
        "blue" => "0000ff",
        "blueviolet" => "8a2be2",
        "brown" => "a52a2a",
        "burlywood" => "deb887",
        "cadetblue" => "5f9ea0",
        "chartreuse" => "7fff00",
        "chocolate" => "d2691e",
        "coral" => "ff7f50",
        "cornflowerblue" => "6495ed",
        "cornsilk" => "fff8dc",
        "crimson" => "dc143c",
        "cyan" => "00ffff",
        "darkblue" => "00008b",
        "darkcyan" => "008b8b",
        "darkgoldenrod" => "b8860b",
        "darkgray" | "darkgrey" => "a9a9a9",
        "darkgreen" => "006400",
        "darkkhaki" => "bdb76b",
        "darkmagenta" => "8b008b",
        "darkolivegreen" => "556b2f",
        "darkorange" => "ff8c00",
        "darkorchid" => "9932cc",
        "darkred" => "8b0000",
        "darksalmon" => "e9967a",
        "darkseagreen" => "8fbc8f",
        "darkslateblue" => "483d8b",
        "darkslategray" | "darkslategrey" => "2f4f4f",
        "darkturquoise" => "00ced1",
        "darkviolet" => "9400d3",
        "deeppink" => "ff1493",
        "deepskyblue" => "00bfff",
        "dimgray" | "dimgrey" => "696969",
        "dodgerblue" => "1e90ff",
        "firebrick" => "b22222",
        "floralwhite" => "fffaf0",
        "forestgreen" => "228b22",
        "fuchsia" => "ff00ff",
        "gainsboro" => "dcdcdc",
        "ghostwhite" => "f8f8ff",
        "gold" => "ffd700",
        "goldenrod" => "daa520",
        "gray" | "grey" => "808080",
        "green" => "008000",
        "greenyellow" => "adff2f",
        "honeydew" => "f0fff0",
        "hotpink" => "ff69b4",
        "indianred" => "cd5c5c",
        "indigo" => "4b0082",
        "ivory" => "fffff0",
        "khaki" => "f0e68c",
        "lavender" => "e6e6fa",
        "lavenderblush" => "fff0f5",
        "lawngreen" => "7cfc00",
        "lemonchiffon" => "fffacd",
        "lightblue" => "add8e6",
        "lightcoral" => "f08080",
        "lightcyan" => "e0ffff",
        "lightgoldenrodyellow" => "fafad2",
        "lightgray" | "lightgrey" => "d3d3d3",
        "lightgreen" => "90ee90",
        "lightpink" => "ffb6c1",
        "lightsalmon" => "ffa07a",
        "lightseagreen" => "20b2aa",
        "lightskyblue" => "87cefa",
        "lightslategray" | "lightslategrey" => "778899",
        "lightsteelblue" => "b0c4de",
        "lightyellow" => "ffffe0",
        "lime" => "00ff00",
        "limegreen" => "32cd32",
        "linen" => "faf0e6",
        "magenta" => "ff00ff",
        "maroon" => "800000",
        "mediumaquamarine" => "66cdaa",
        "mediumblue" => "0000cd",
        "mediumorchid" => "ba55d3",
        "mediumpurple" => "9370db",
        "mediumseagreen" => "3cb371",
        "mediumslateblue" => "7b68ee",
        "mediumspringgreen" => "00fa9a",
        "mediumturquoise" => "48d1cc",
        "mediumvioletred" => "c71585",
        "midnightblue" => "191970",
        "mintcream" => "f5fffa",
        "mistyrose" => "ffe4e1",
        "moccasin" => "ffe4b5",
        "navajowhite" => "ffdead",
        "navy" => "000080",
        "oldlace" => "fdf5e6",
        "olive" => "808000",
        "olivedrab" => "6b8e23",
        "orange" => "ffa500",
        "orangered" => "ff4500",
        "orchid" => "da70d6",
        "palegoldenrod" => "eee8aa",
        "palegreen" => "98fb98",
        "paleturquoise" => "afeeee",
        "palevioletred" => "db7093",
        "papayawhip" => "ffefd5",
        "peachpuff" => "ffdab9",
        "peru" => "cd853f",
        "pink" => "ffc0cb",
        "plum" => "dda0dd",
        "powderblue" => "b0e0e6",
        "purple" => "800080",
        "red" => "ff0000",
        "rosybrown" => "bc8f8f",
        "royalblue" => "4169e1",
        "saddlebrown" => "8b4513",
        "salmon" => "fa8072",
        "sandybrown" => "f4a460",
        "seagreen" => "2e8b57",
        "seashell" => "fff5ee",
        "sienna" => "a0522d",
        "silver" => "c0c0c0",
        "skyblue" => "87ceeb",
        "slateblue" => "6a5acd",
        "slategray" | "slategrey" => "708090",
        "snow" => "fffafa",
        "springgreen" => "00ff7f",
        "steelblue" => "4682b4",
        "tan" => "d2b48c",
        "teal" => "008080",
        "thistle" => "d8bfd8",
        "tomato" => "ff6347",
        "turquoise" => "40e0d0",
        "violet" => "ee82ee",
        "wheat" => "f5deb3",
        "white" => "ffffff",
        "whitesmoke" => "f5f5f5",
        "yellow" => "ffff00",
        "yellowgreen" => "9acd32",
        _ => return None,
    };

    parse_hex_color(hex)
}
