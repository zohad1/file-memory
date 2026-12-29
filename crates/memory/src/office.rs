use crate::zip::Zip;
use std::collections::HashMap;

enum Token<'a> {
    /// Name without its prefix, and all attributes as they are written.
    Open(&'a str, &'a str),
    Close(&'a str),
    Text(String),
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|end| *end < 12) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let code = &rest[1..end];
        let sign = match code {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => (code
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok()))
            .or_else(|| code.strip_prefix('#')?.parse().ok())
            .and_then(char::from_u32),
        };
        match sign {
            Some(sign) => out.push(sign),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

fn each_token<'a>(xml: &'a str, mut found: impl FnMut(Token<'a>)) {
    let mut rest = xml;
    while let Some(at) = rest.find('<') {
        if at > 0 {
            found(Token::Text(plain(&rest[..at])));
        }
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { return };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if tag.starts_with(['?', '!']) {
            continue;
        }
        let short = |name: &'a str| name.rsplit(':').next().unwrap_or(name);
        if let Some(name) = tag.strip_prefix('/') {
            found(Token::Close(short(name.trim())));
            continue;
        }
        let inside = tag.strip_suffix('/').unwrap_or(tag);
        let (name, attributes) = inside
            .split_once(|sign: char| sign.is_whitespace())
            .unwrap_or((inside, ""));
        found(Token::Open(short(name), attributes));
        if inside.len() < tag.len() {
            found(Token::Close(short(name)));
        }
    }
}

fn attribute(all: &str, name: &str) -> Option<String> {
    let start = format!("{name}=\"");
    let at = (all.match_indices(&start))
        .find(|(at, _)| *at == 0 || all[..*at].ends_with(char::is_whitespace))?
        .0;
    let value = &all[at + start.len()..];
    Some(plain(&value[..value.find('"')?]))
}

/// The paragraphs of a page of Word or a slide of PowerPoint.
fn paragraphs(xml: &str) -> Vec<String> {
    let (mut all, mut line, mut inside) = (Vec::new(), String::new(), false);
    each_token(xml, |token| match token {
        Token::Open("t", _) => inside = true,
        Token::Close("t") => inside = false,
        Token::Open("tab", _) => line.push('\t'),
        Token::Open("br", _) => line.push(' '),
        Token::Text(text) if inside => line.push_str(&text),
        Token::Close("p") => {
            if !line.trim().is_empty() {
                all.push(std::mem::take(&mut line));
            }
            line.clear();
        }
        _ => {}
    });
    all
}

fn number_in(name: &str) -> u32 {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The text of a Word file, one paragraph on each line.
pub fn word(bytes: &[u8]) -> Option<String> {
    let zip = Zip::open(bytes)?;
    Some(paragraphs(&zip.text("word/document.xml")?).join("\n"))
}

/// The text of a presentation, slide after slide.
pub fn slides(bytes: &[u8]) -> Option<String> {
    let zip = Zip::open(bytes)?;
    let mut names: Vec<&str> = (zip.names())
        .filter(|name| name.starts_with("ppt/slides/slide") && name.ends_with(".xml"))
        .collect();
    names.sort_by_key(|name| number_in(name));
    let mut all = Vec::new();
    for (i, name) in names.iter().enumerate() {
        all.push(format!("Slide {}", i + 1));
        all.extend(paragraphs(&zip.text(name)?));
    }
    Some(all.join("\n"))
}

/// The cells of a table: sheet, place and value, in their order.
pub fn cells(bytes: &[u8]) -> Option<Vec<(String, String, String)>> {
    let zip = Zip::open(bytes)?;
    let mut shared = Vec::new();
    if let Some(xml) = zip.text("xl/sharedStrings.xml") {
        let (mut text, mut inside, mut hint) = (String::new(), false, false);
        each_token(&xml, |token| match token {
            // How a word in Japanese is read is not a part of the text.
            Token::Open("rPh", _) => hint = true,
            Token::Close("rPh") => hint = false,
            Token::Open("t", _) => inside = !hint,
            Token::Close("t") => inside = false,
            Token::Text(one) if inside => text.push_str(&one),
            Token::Close("si") => shared.push(std::mem::take(&mut text)),
            _ => {}
        });
    }
    let mut files = HashMap::new();
    each_token(&zip.text("xl/_rels/workbook.xml.rels")?, |token| {
        if let Token::Open("Relationship", all) = token
            && let (Some(id), Some(to)) = (attribute(all, "Id"), attribute(all, "Target"))
        {
            let to = to
                .strip_prefix('/')
                .map_or_else(|| format!("xl/{to}"), str::to_owned);
            files.insert(id, to);
        }
    });
    let mut sheets = Vec::new();
    each_token(&zip.text("xl/workbook.xml")?, |token| {
        if let Token::Open("sheet", all) = token
            && let (Some(name), Some(id)) = (attribute(all, "name"), attribute(all, "r:id"))
        {
            sheets.push((name, id));
        }
    });
    let mut cells = Vec::new();
    for (sheet, id) in sheets {
        let Some(xml) = files.get(&id).and_then(|name| zip.text(name)) else {
            continue;
        };
        let (mut at, mut kind) = (String::new(), String::new());
        let (mut value, mut inside) = (String::new(), false);
        each_token(&xml, |token| match token {
            Token::Open("c", all) => {
                at = attribute(all, "r").unwrap_or_default();
                kind = attribute(all, "t").unwrap_or_default();
                value.clear();
            }
            Token::Open("v" | "t", _) => inside = true,
            Token::Close("v" | "t") => inside = false,
            Token::Text(text) if inside => value.push_str(&text),
            Token::Close("c") if !value.is_empty() => {
                let text = if kind == "s" {
                    let known = value.parse().ok().and_then(|i: usize| shared.get(i));
                    known.cloned().unwrap_or_default()
                } else {
                    std::mem::take(&mut value)
                };
                cells.push((sheet.clone(), at.clone(), text));
            }
            _ => {}
        });
    }
    Some(cells)
}
