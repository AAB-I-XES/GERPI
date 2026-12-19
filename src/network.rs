use std::time::Duration;

const SEARCH_ENDPOINT: &str = "https://html.duckduckgo.com/html/?q=";

pub fn resolve_input(input: &str) -> String {
    let input = input.trim();
    if input.contains("://") || looks_like_host(input) {
        if input.contains("://") {
            input.to_string()
        } else {
            format!("https://{input}")
        }
    } else {
        format!("{SEARCH_ENDPOINT}{}", encode_query(input))
    }
}

pub fn fetch(input: &str) -> Result<(String, String), String> {
    let url = resolve_input(input);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("KARPE1/0.1 (learning browser)")
        .build()
        .map_err(|error| format!("Could not create network client: {error}"))?;
    let (final_url, mut body) = fetch_url(&client, &url)?;
    let styles = fetch_linked_stylesheets(&client, &final_url, &body);
    if !styles.is_empty() {
        let injected = styles
            .into_iter()
            .map(|style| format!("<style>{style}</style>"))
            .collect::<String>();
        if let Some(index) = body.to_ascii_lowercase().find("</head>") {
            body.insert_str(index, &injected);
        } else {
            body.insert_str(0, &injected);
        }
    }
    Ok((final_url, body))
}

pub fn fetch_image(document_url: &str, source: &str) -> Result<crate::image::RgbaImage, String> {
    let url = resolve_resource_url(document_url, source)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("KARPE1/0.1 (learning browser)")
        .build()
        .map_err(|error| format!("Could not create image client: {error}"))?;
    let response = client
        .get(url.clone())
        .send()
        .map_err(|error| format!("Could not load image {url}: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Image request failed for {url}: {error}"))?;
    let response_url = reqwest::Url::parse(&url)
        .map_err(|error| format!("Invalid resolved image URL {url}: {error}"))?;
    let is_svg = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(';').next().unwrap_or("").trim() == "image/svg+xml")
        || response_url.path().to_ascii_lowercase().ends_with(".svg");
    if response
        .content_length()
        .is_some_and(|length| length > 32 * 1024 * 1024)
    {
        return Err(format!(
            "Image response from {url} exceeds the 32 MiB limit."
        ));
    }
    let bytes = response
        .bytes()
        .map_err(|error| format!("Could not read image from {url}: {error}"))?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(format!(
            "Image response from {url} exceeds the 32 MiB limit."
        ));
    }
    if is_svg {
        let source = std::str::from_utf8(&bytes)
            .map_err(|error| format!("SVG response from {url} is not valid UTF-8: {error}"))?;
        crate::image::decode_svg_rects(source)
            .map_err(|error| format!("Could not render SVG image {url}: {error}"))
    } else {
        crate::image::RgbaImage::decode(&bytes)
            .map_err(|error| format!("Could not decode image {url}: {error}"))
    }
}

pub fn fetch_font(document_url: &str, source: &str) -> Result<Vec<u8>, String> {
    let url = resolve_resource_url(document_url, source)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("KARPE1/0.1 (learning browser)")
        .build()
        .map_err(|error| format!("Could not create font client: {error}"))?;
    let response = client
        .get(&url)
        .send()
        .map_err(|error| format!("Could not load font {url}: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Font request failed for {url}: {error}"))?;
    if response
        .content_length()
        .is_some_and(|length| length > 32 * 1024 * 1024)
    {
        return Err(format!(
            "Font response from {url} exceeds the 32 MiB limit."
        ));
    }
    let bytes = response
        .bytes()
        .map_err(|error| format!("Could not read font from {url}: {error}"))?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(format!(
            "Font response from {url} exceeds the 32 MiB limit."
        ));
    }
    Ok(bytes.to_vec())
}

pub fn resolve_resource_url(document_url: &str, source: &str) -> Result<String, String> {
    let base = reqwest::Url::parse(document_url)
        .map_err(|error| format!("Invalid document URL {document_url}: {error}"))?;
    let url = base
        .join(source.trim())
        .map_err(|error| format!("Could not resolve resource URL {source}: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("Unsupported resource URL scheme: {}", url.scheme()));
    }
    Ok(url.to_string())
}

fn fetch_url(client: &reqwest::blocking::Client, url: &str) -> Result<(String, String), String> {
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("Could not load {url}: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("The server returned HTTP {status} for {url}"));
    }
    let final_url = response.url().to_string();
    let body = response
        .text()
        .map_err(|error| format!("Could not read response from {final_url}: {error}"))?;
    Ok((final_url, body))
}

fn fetch_linked_stylesheets(
    client: &reqwest::blocking::Client,
    document_url: &str,
    html: &str,
) -> Vec<String> {
    let mut styles = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.to_ascii_lowercase().find("<link") {
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..start + end + 1];
        let lower = tag.to_ascii_lowercase();
        if lower.contains("stylesheet") {
            if let Some(href) = attribute(tag, "href") {
                if let Ok(url) = reqwest::Url::parse(document_url).and_then(|base| base.join(&href))
                {
                    if let Ok((_, stylesheet)) = fetch_url(client, url.as_str()) {
                        styles.push(stylesheet);
                    }
                }
            }
        }
        rest = &rest[start + end + 1..];
    }
    styles
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{name}=");
    let start = lower.find(&needle)? + needle.len();
    let remaining = &tag[start..].trim_start();
    let quote = remaining.chars().next()?;
    if quote == '"' || quote == '\'' {
        let end = remaining[1..].find(quote)? + 1;
        Some(remaining[1..end].to_string())
    } else {
        Some(
            remaining
                .split(|character: char| character.is_ascii_whitespace() || character == '>')
                .next()?
                .to_string(),
        )
    }
}

fn looks_like_host(input: &str) -> bool {
    let first = input.split('/').next().unwrap_or_default();
    first.contains('.') && !input.contains(' ')
}

fn encode_query(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{fetch, fetch_image, resolve_input};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn resolves_urls_and_searches() {
        assert_eq!(resolve_input("example.com"), "https://example.com");
        assert_eq!(
            resolve_input("rust programming"),
            "https://html.duckduckgo.com/html/?q=rust+programming"
        );
    }

    #[test]
    fn loads_relative_image_urls_and_decodes_png() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        ::image::DynamicImage::ImageRgba8(::image::RgbaImage::from_pixel(
            1,
            1,
            ::image::Rgba([12, 34, 56, 255]),
        ))
        .write_to(&mut png, ::image::ImageFormat::Png)
        .unwrap();
        let png = png.into_inner();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                png.len()
            )
            .unwrap();
            stream.write_all(&png).unwrap();
        });

        let image = fetch_image(
            &format!("http://{address}/pages/index.html"),
            "../images/pixel.png",
        )
        .unwrap();
        server.join().unwrap();
        assert_eq!(image.width, 1);
        assert_eq!(image.height, 1);
        assert_eq!(image.pixels, [12, 34, 56, 255]);
    }

    #[test]
    fn fetched_stylesheets_reach_computed_dom_styles() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 1024];
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let body = if path.ends_with(".css") {
                    ".note { color: blue; font-size: 19px; }"
                } else {
                    r#"<html><head><link rel="stylesheet" href="/assets/site.css"></head><body><p class="note">External rule</p></body></html>"#
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    if path.ends_with(".css") {
                        "text/css"
                    } else {
                        "text/html"
                    },
                    body.len(),
                    body
                )
                .unwrap();
            }
        });

        let (url, html) = fetch(&format!("http://{address}/index.html")).unwrap();
        server.join().unwrap();
        let document = crate::html::parse(&html);
        let stylesheet = crate::css::Stylesheet::from_html(&html);
        let paragraph = document.find_first(".note").unwrap();
        let style = stylesheet.computed_style(paragraph, &[], &crate::css::Style::default());

        assert_eq!(url, format!("http://{address}/index.html"));
        assert_eq!(style.color.0, [40, 90, 210, 255]);
        assert_eq!(style.font_size, 19);
    }
}
