use pulldown_cmark::{html, Event, Options, Parser, Tag, TagEnd, CodeBlockKind};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

// ── Data structures ──────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Page {
    slug: String,
    title: String,
    description: String,
    body_html: String,
    path: PathBuf,
}

#[derive(Debug, Clone)]
enum NavItem {
    Separator(String),
    Link { slug: String, title: String },
}

// ── Frontmatter parser ───────────────────────────────────────────────

fn parse_frontmatter(content: &str) -> (HashMap<String, String>, &str) {
    let mut meta = HashMap::new();
    if !content.starts_with("---") {
        return (meta, content);
    }
    if let Some(end) = content[3..].find("\n---") {
        let front = &content[3..3 + end];
        let body = &content[3 + end + 4..];
        for line in front.lines() {
            if let Some((key, val)) = line.split_once(':') {
                let key = key.trim().to_string();
                let val = val.trim().trim_matches('"').trim_matches('\'').to_string();
                meta.insert(key, val);
            }
        }
        (meta, body.trim_start_matches('\n'))
    } else {
        (meta, content)
    }
}

// ── MDX → Markdown stripping ─────────────────────────────────────────

fn strip_mdx(content: &str) -> String {
    let mut result = String::new();
    let mut in_callout = false;
    let mut callout_type = String::new();
    let mut callout_body = String::new();

    for line in content.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("import ") || trimmed.starts_with("export ") {
            continue;
        }

        if trimmed.starts_with("<Cards>") || trimmed.starts_with("</Cards>") {
            continue;
        }
        if trimmed.starts_with("<Card ") {
            if let (Some(title), Some(href)) = (
                extract_attr(trimmed, "title"),
                extract_attr(trimmed, "href"),
            ) {
                result.push_str(&format!("- [{}]({})\n", title, href));
            }
            continue;
        }

        if trimmed.starts_with("<Callout") {
            in_callout = true;
            callout_type = extract_attr(trimmed, "type")
                .unwrap_or_else(|| "info".to_string());
            callout_body.clear();
            continue;
        }
        if trimmed == "</Callout>" {
            let label = match callout_type.as_str() {
                "warn" | "warning" => "⚠ Warning",
                "error" | "danger" => "⛔ Error",
                _ => "ℹ Note",
            };
            result.push_str(&format!("> **{}**: {}\n\n", label, callout_body.trim()));
            in_callout = false;
            continue;
        }
        if in_callout {
            callout_body.push_str(trimmed);
            callout_body.push(' ');
            continue;
        }

        result.push_str(line);
        result.push('\n');
    }
    result
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    if let Some(start) = tag.find(&needle) {
        let rest = &tag[start + needle.len()..];
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
    }
    None
}

// ── Markdown → HTML ──────────────────────────────────────────────────

fn markdown_to_html(markdown: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);

    let parser = Parser::new_ext(markdown, opts);

    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_content = String::new();
    let mut events: Vec<Event> = Vec::new();

    for event in parser {
        match &event {
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                code_lang = match kind {
                    CodeBlockKind::Fenced(lang) => lang.to_string(),
                    _ => String::new(),
                };
                code_content.clear();
                continue;
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                let lang_class = if code_lang.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", code_lang)
                };
                let highlighted = if code_lang.is_empty() {
                    html_escape(&code_content)
                } else {
                    highlight_code(&code_content, &code_lang)
                };
                let html_block = format!(
                    "<pre><code{}>{}</code></pre>\n",
                    lang_class, highlighted
                );
                events.push(Event::Html(html_block.into()));
                continue;
            }
            Event::Text(text) if in_code_block => {
                code_content.push_str(text);
                continue;
            }
            _ => {}
        }
        events.push(event);
    }

    let mut html_output = String::new();
    html::push_html(&mut html_output, events.into_iter());
    fix_links(&html_output)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// ── Syntax highlighting (CSS-only, zero JS) ─────────────────────────

fn highlight_code(code: &str, lang: &str) -> String {
    match lang {
        "rust" | "plang" | "asm" | "nasm" | "fasm" => highlight_plang(code),
        "bash" | "sh" | "shell" => highlight_shell(code),
        _ => html_escape(code),
    }
}

fn highlight_plang(code: &str) -> String {
    let mut result = String::new();
    for line in code.lines() {
        let trimmed = line.trim_start();

        // Full-line comments
        if trimmed.starts_with("//") {
            let indent = &line[..line.len() - trimmed.len()];
            result.push_str(&format!(
                "{}<span class=\"cmt\">{}</span>\n",
                html_escape(indent),
                html_escape(trimmed)
            ));
            continue;
        }

        // Find inline comment position (outside strings)
        let comment_pos = find_comment_pos(trimmed);
        let (code_part, comment_part) = if let Some(pos) = comment_pos {
            (&trimmed[..pos], Some(&trimmed[pos..]))
        } else {
            (trimmed, None)
        };

        let indent = &line[..line.len() - trimmed.len()];
        result.push_str(&html_escape(indent));
        result.push_str(&highlight_tokens(code_part));

        if let Some(cmt) = comment_part {
            result.push_str(&format!("<span class=\"cmt\">{}</span>", html_escape(cmt)));
        }
        result.push('\n');
    }
    result
}

fn find_comment_pos(line: &str) -> Option<usize> {
    let mut in_string = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_string = !in_string;
        }
        if !in_string && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn highlight_tokens(code: &str) -> String {
    let keywords = [
        "fn", "let", "struct", "use", "if", "else", "loop", "while", "for",
        "return", "match", "pub", "mut", "const", "static", "break", "continue",
        "entry", "end", "struc", "namespace",
    ];
    let types = [
        "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64",
        "String", "bool", "usize", "isize", "f32", "f64",
    ];
    let registers = [
        "r0", "r1", "r2", "r3", "r4", "r5",
        "ret0", "ret1",
        "l0", "l1", "l2", "l3",
        "rax", "rbx", "rcx", "rdx", "rdi", "rsi", "rbp", "rsp",
        "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
        "eax", "ebx", "ecx", "edx",
        "al", "bl", "cl", "dl",
    ];

    let mut result = String::new();
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // String literals
        if chars[i] == '"' {
            let mut s = String::new();
            s.push(chars[i]);
            i += 1;
            while i < chars.len() {
                s.push(chars[i]);
                if chars[i] == '"' && (s.len() < 2 || chars[i - 1] != '\\') {
                    i += 1;
                    break;
                }
                i += 1;
            }
            result.push_str(&format!("<span class=\"str\">{}</span>", html_escape(&s)));
            continue;
        }

        // Numbers
        if chars[i].is_ascii_digit()
            && (i == 0 || !chars[i - 1].is_alphanumeric() && chars[i - 1] != '_')
        {
            let mut num = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == 'x' || chars[i] == 'o' || chars[i] == 'b') {
                num.push(chars[i]);
                i += 1;
            }
            result.push_str(&format!("<span class=\"num\">{}</span>", html_escape(&num)));
            continue;
        }

        // Operators: ->, =>, ::, &
        if i + 1 < chars.len() {
            let two: String = chars[i..i + 2].iter().collect();
            if two == "->" || two == "=>" || two == "::" {
                result.push_str(&format!("<span class=\"op\">{}</span>", html_escape(&two)));
                i += 2;
                continue;
            }
        }

        // Words (identifiers/keywords)
        if chars[i].is_alphanumeric() || chars[i] == '_' {
            let mut word = String::new();
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                word.push(chars[i]);
                i += 1;
            }

            // Check for os.* pattern (syscalls)
            if word == "os" && i < chars.len() && chars[i] == '.' {
                let mut full = word.clone();
                full.push('.');
                i += 1;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    full.push(chars[i]);
                    i += 1;
                }
                result.push_str(&format!("<span class=\"mac\">{}</span>", html_escape(&full)));
                continue;
            }

            // .len() method
            if word == "len" && start > 0 && chars[start - 1] == '.' {
                result.push_str(&format!("<span class=\"fn-name\">{}</span>", html_escape(&word)));
                continue;
            }

            if keywords.contains(&word.as_str()) {
                result.push_str(&format!("<span class=\"kw\">{}</span>", html_escape(&word)));
            } else if types.contains(&word.as_str()) {
                result.push_str(&format!("<span class=\"typ\">{}</span>", html_escape(&word)));
            } else if registers.contains(&word.as_str()) {
                result.push_str(&format!("<span class=\"reg\">{}</span>", html_escape(&word)));
            } else if i < chars.len() && chars[i] == '(' {
                // Function call
                result.push_str(&format!("<span class=\"fn-name\">{}</span>", html_escape(&word)));
            } else if word.chars().next().map_or(false, |c| c.is_uppercase()) {
                // Type-like (starts with uppercase)
                result.push_str(&format!("<span class=\"typ\">{}</span>", html_escape(&word)));
            } else {
                result.push_str(&html_escape(&word));
            }
            continue;
        }

        // & operator
        if chars[i] == '&' {
            result.push_str("<span class=\"op\">&amp;</span>");
            i += 1;
            continue;
        }

        // Default: single char
        let mut c_str = String::new();
        c_str.push(chars[i]);
        result.push_str(&html_escape(&c_str));
        i += 1;
    }

    result
}

fn highlight_shell(code: &str) -> String {
    let mut result = String::new();
    for line in code.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            let indent = &line[..line.len() - trimmed.len()];
            result.push_str(&format!(
                "{}<span class=\"cmt\">{}</span>\n",
                html_escape(indent),
                html_escape(trimmed)
            ));
        } else if trimmed.starts_with('$') {
            let indent = &line[..line.len() - trimmed.len()];
            result.push_str(&format!(
                "{}<span class=\"op\">$</span>{}\n",
                html_escape(indent),
                html_escape(&trimmed[1..])
            ));
        } else {
            result.push_str(&html_escape(line));
            result.push('\n');
        }
    }
    result
}

fn fix_links(html: &str) -> String {
    let mut output = String::new();
    let mut rest = html;

    while let Some(pos) = rest.find("href=\"/docs/") {
        output.push_str(&rest[..pos]);
        let after = &rest[pos + 12..];
        if let Some(end) = after.find('"') {
            let path = &after[..end];
            let html_path = format!("{}.html", path.replace('/', "-"));
            output.push_str(&format!("href=\"{}\"", html_path));
            rest = &after[end + 1..];
        } else {
            output.push_str(&rest[pos..pos + 12]);
            rest = after;
        }
    }
    output.push_str(rest);
    output
}

// ── Navigation ───────────────────────────────────────────────────────

fn build_nav(content_dir: &Path) -> Vec<NavItem> {
    let meta_path = content_dir.join("meta.json");
    let meta_str = fs::read_to_string(&meta_path).unwrap_or_default();
    let pages = parse_meta_pages(&meta_str);
    let mut nav = Vec::new();

    for entry in pages {
        if entry.starts_with("---") && entry.ends_with("---") {
            let label = entry.trim_matches('-').to_string();
            nav.push(NavItem::Separator(label));
        } else if entry.starts_with("...") {
            let subdir = &entry[3..];
            let sub_meta_path = content_dir.join(subdir).join("meta.json");
            let sub_meta_str = fs::read_to_string(&sub_meta_path).unwrap_or_default();
            let sub_pages = parse_meta_pages(&sub_meta_str);

            for sub_entry in sub_pages {
                let slug = format!("{}/{}", subdir, sub_entry);
                let mdx_path = content_dir.join(subdir).join(format!("{}.mdx", sub_entry));
                let title = read_title(&mdx_path).unwrap_or_else(|| sub_entry.clone());
                nav.push(NavItem::Link { slug, title });
            }
        } else {
            let mdx_path = content_dir.join(format!("{}.mdx", entry));
            let title = read_title(&mdx_path).unwrap_or_else(|| entry.clone());
            nav.push(NavItem::Link { slug: entry, title });
        }
    }
    nav
}

fn parse_meta_pages(json: &str) -> Vec<String> {
    let mut pages = Vec::new();
    if let Some(start) = json.find("\"pages\"") {
        let rest = &json[start..];
        if let Some(arr_start) = rest.find('[') {
            if let Some(arr_end) = rest.find(']') {
                let arr = &rest[arr_start + 1..arr_end];
                for item in arr.split(',') {
                    let item = item.trim().trim_matches('"').trim();
                    if !item.is_empty() {
                        pages.push(item.to_string());
                    }
                }
            }
        }
    }
    pages
}

fn read_title(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let (meta, _) = parse_frontmatter(&content);
    meta.get("title").cloned()
}

// ── HTML template ────────────────────────────────────────────────────

fn render_nav_html(nav: &[NavItem], current_slug: &str) -> String {
    let mut html = String::from("<nav class=\"sidebar\">\n<a href=\"index.html\" class=\"logo\"><span class=\"dot\"></span>plang</a>\n");

    for item in nav {
        match item {
            NavItem::Separator(label) => {
                html.push_str(&format!("<div class=\"nav-sep\">{}</div>\n", label));
            }
            NavItem::Link { slug, title } => {
                if slug == "index" { continue; }
                let href = format!("{}.html", slug.replace('/', "-"));
                let active = if slug == current_slug { " class=\"active\"" } else { "" };
                html.push_str(&format!(
                    "<a href=\"{}\"{}>{}</a>\n",
                    href, active, title
                ));
            }
        }
    }

    html.push_str("</nav>\n");
    html
}

fn render_page(page: &Page, nav: &[NavItem], prev: Option<&Page>, next: Option<&Page>) -> String {
    let nav_html = render_nav_html(nav, &page.slug);

    let mut footer_nav = String::new();
    if let Some(p) = prev {
        let href = if p.slug == "index" {
            "index.html".to_string()
        } else {
            format!("{}.html", p.slug.replace('/', "-"))
        };
        footer_nav.push_str(&format!(
            "<a href=\"{}\" class=\"prev\">← {}</a>",
            href, p.title
        ));
    }
    if let Some(n) = next {
        let href = if n.slug == "index" {
            "index.html".to_string()
        } else {
            format!("{}.html", n.slug.replace('/', "-"))
        };
        footer_nav.push_str(&format!(
            "<a href=\"{}\" class=\"next\">{} →</a>",
            href, n.title
        ));
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title} — Plang</title>
<meta name="description" content="{description}">
<link rel="stylesheet" href="style.css">
</head>
<body>
{nav}
<main>
<article>
{body}
</article>
<div class="page-nav">
{footer_nav}
</div>
</main>
</body>
</html>
"#,
        title = page.title,
        description = page.description,
        nav = nav_html,
        body = page.body_html,
        footer_nav = footer_nav,
    )
}

// ── CSS ──────────────────────────────────────────────────────────────

const CSS: &str = r#"/* ── Self-hosted webfonts (punkolink.com design system) ── */
@font-face {
  font-family: 'IBM Plex Sans';
  font-style: normal;
  font-weight: 400;
  font-display: swap;
  src: url('assets/fonts/IBMPlexSans-Regular.woff2') format('woff2');
}
@font-face {
  font-family: 'IBM Plex Sans';
  font-style: normal;
  font-weight: 600;
  font-display: swap;
  src: url('assets/fonts/IBMPlexSans-SemiBold.woff2') format('woff2');
}
@font-face {
  font-family: 'IBM Plex Sans';
  font-style: normal;
  font-weight: 700;
  font-display: swap;
  src: url('assets/fonts/IBMPlexSans-Bold.woff2') format('woff2');
}
@font-face {
  font-family: 'Space Mono';
  font-style: normal;
  font-weight: 400;
  font-display: swap;
  src: url('assets/fonts/SpaceMono-Regular.woff2') format('woff2');
}
@font-face {
  font-family: 'Space Mono';
  font-style: normal;
  font-weight: 700;
  font-display: swap;
  src: url('assets/fonts/SpaceMono-Bold.woff2') format('woff2');
}

/* ── Variables (exact punkolink.com tokens) ── */
:root {
  --bg: #080808;
  --surface: #0f0f0f;
  --surface-2: #161616;
  --border: #2a2a2a;
  --text: #f5f5f5;
  --text-muted: #888888;
  --accent: #3B82F6;
  --accent-dark: #2563EB;
  --accent-contrast: #080808;
  --accent-soft: rgba(59, 130, 246, 0.15);

  --font-sans: 'IBM Plex Sans', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
  --font-mono: 'Space Mono', 'SFMono-Regular', Consolas, monospace;

  --weight-regular: 400;
  --weight-medium: 600;
  --weight-bold: 700;

  --text-h1: 2rem;
  --text-h2: clamp(1.5rem, 2vw, 1.75rem);
  --text-h3: 1.25rem;
  --text-body: 1rem;
  --text-secondary: 0.875rem;
  --text-mono: 0.875rem;

  --space-1: 4px;
  --space-2: 8px;
  --space-3: 16px;
  --space-4: 24px;
  --space-6: 32px;
  --space-8: 48px;

  --transition: 0.15s ease;
  --content-max: 1100px;
  --measure: 760px;
}

/* ── Reset ── */
*, ::after, ::before {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}

html { scroll-behavior: smooth; }

body {
  font-family: var(--font-sans);
  font-size: var(--text-body);
  line-height: 1.6;
  color: var(--text);
  background: var(--bg);
  -webkit-font-smoothing: antialiased;
  display: grid;
  grid-template-columns: 260px 1fr;
  min-height: 100vh;
}

::selection {
  background: var(--accent);
  color: var(--accent-contrast);
}

::-webkit-scrollbar { width: 8px; }
::-webkit-scrollbar-track { background: var(--bg); }
::-webkit-scrollbar-thumb { background: var(--border); }
::-webkit-scrollbar-thumb:hover { background: var(--accent); }

a { color: inherit; text-decoration: none; }

h1, h2, h3 {
  font-family: var(--font-sans);
  font-weight: var(--weight-bold);
}
h1 { line-height: 1.2; }
h2 { line-height: 1.25; }
h3 { line-height: 1.3; }

/* ── Sidebar ── */
.sidebar {
  position: sticky;
  top: 0;
  height: 100vh;
  overflow-y: auto;
  background: var(--surface);
  border-right: 1px solid var(--border);
  padding: var(--space-4) 0;
  display: flex;
  flex-direction: column;
}

.logo {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-family: var(--font-sans);
  font-weight: var(--weight-bold);
  font-size: 1.25rem;
  letter-spacing: -.01em;
  color: var(--text);
  padding: 0 var(--space-4) var(--space-4);
  border-bottom: 1px solid var(--border);
  margin-bottom: var(--space-3);
  text-decoration: none;
}

.dot {
  width: 8px;
  height: 8px;
  background: var(--accent);
  border-radius: 50%;
  display: inline-block;
  flex-shrink: 0;
}

.nav-sep {
  font-family: var(--font-mono);
  font-size: 12px;
  letter-spacing: .15em;
  text-transform: uppercase;
  color: var(--text-muted);
  padding: var(--space-4) var(--space-4) var(--space-1);
}

.sidebar a {
  display: block;
  padding: var(--space-1) var(--space-4);
  color: var(--text-muted);
  text-decoration: none;
  font-size: var(--text-secondary);
  border-left: 2px solid transparent;
  transition: color var(--transition), border-color var(--transition), background var(--transition);
}

.sidebar a:hover {
  color: var(--text);
  background: rgba(255,255,255,.02);
}

.sidebar a.active {
  color: var(--accent);
  border-left-color: var(--accent);
  background: var(--accent-soft);
}

/* ── Main content ── */
main {
  max-width: var(--measure);
  padding: var(--space-8) var(--space-6) var(--space-8);
  width: 100%;
}

article { min-width: 0; }

/* ── Prose (article content) ── */
h1 {
  font-size: var(--text-h1);
  color: var(--text);
  margin: 0 0 var(--space-6);
  letter-spacing: -.01em;
}

h2 {
  font-size: 1.6rem;
  color: var(--text);
  margin: var(--space-8) 0 var(--space-3);
  padding-bottom: var(--space-3);
  border-bottom: 1px solid var(--border);
  letter-spacing: -.01em;
}

h3 {
  font-size: var(--text-h3);
  color: var(--text);
  margin: var(--space-6) 0 var(--space-3);
  letter-spacing: -.01em;
}

h4 {
  font-size: 1.05rem;
  color: var(--text);
  margin: var(--space-4) 0 var(--space-2);
}

p {
  color: var(--text-muted);
  font-size: var(--text-body);
  line-height: 1.8;
  margin-bottom: var(--space-3);
}

strong { color: var(--text); }

a:not(.logo):not(.sidebar a):not(.page-nav a) {
  color: var(--accent);
  border-bottom: 1px solid var(--accent);
}

a:not(.logo):not(.sidebar a):not(.page-nav a):hover {
  color: var(--accent-dark);
  border-color: var(--accent-dark);
}

ul, ol {
  color: var(--text-muted);
  margin: 0 0 var(--space-3) var(--space-6);
  line-height: 1.8;
}

li { margin-bottom: var(--space-1); }
li > ul, li > ol { margin-bottom: 0; }

hr {
  border: none;
  border-top: 1px solid var(--border);
  margin: var(--space-8) 0;
}

/* ── Code ── */
code {
  font-family: var(--font-mono);
  background: var(--surface-2);
  border: 1px solid var(--border);
  padding: 2px 6px;
  font-size: .85em;
  color: var(--accent);
}

pre {
  background: var(--surface);
  border: 1px solid var(--border);
  padding: var(--space-3);
  overflow-x: auto;
  margin-bottom: var(--space-3);
}

pre code {
  background: none;
  border: none;
  padding: 0;
  color: var(--text);
  font-size: var(--text-mono);
}

/* ── Tables ── */
.table-wrap { overflow-x: auto; margin-bottom: var(--space-3); }

table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--text-secondary);
}

th, td {
  text-align: left;
  vertical-align: top;
  padding: var(--space-3);
  border: 1px solid var(--border);
}

th {
  font-family: var(--font-mono);
  font-size: .75rem;
  text-transform: uppercase;
  letter-spacing: .06em;
  color: var(--text-muted);
  background: var(--surface-2);
}

td {
  color: var(--text-muted);
  line-height: 1.6;
}

/* ── Blockquote ── */
blockquote {
  border-left: 3px solid var(--accent);
  padding-left: var(--space-3);
  margin: 0 0 var(--space-3);
  color: var(--text);
  font-style: normal;
}

blockquote p { margin-bottom: 0; }

/* ── Page nav ── */
.page-nav {
  display: flex;
  justify-content: space-between;
  margin-top: var(--space-8);
  padding-top: var(--space-6);
  border-top: 1px solid var(--border);
  gap: var(--space-3);
}

.page-nav a {
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  font-size: var(--text-secondary);
  font-weight: var(--weight-bold);
  text-transform: uppercase;
  letter-spacing: .05em;
  color: var(--text-muted);
  transition: border-color var(--transition), background-color var(--transition), color var(--transition);
}

.page-nav a:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--text);
}

.page-nav .next { margin-left: auto; }

/* ── Syntax highlighting (CSS-only, matches punkolink dark theme) ── */
.kw { color: #c678dd; }         /* keywords: fn, let, struct, use, if, else, loop */
.typ { color: #e5c07b; }        /* types: u8, u64, String */
.str { color: #98c379; }        /* string literals */
.cmt { color: #5c6370; font-style: italic; } /* comments */
.num { color: #d19a66; }        /* numbers */
.fn-name { color: #61afef; }    /* function names */
.op { color: #56b6c2; }         /* operators: ->, =>, ::, & */
.mac { color: #e06c75; }        /* macros, syscalls, os.* */
.field { color: #e06c75; }      /* struct fields */
.reg { color: #61afef; }        /* registers: r0, r1, ret0 */
.dir { color: #c678dd; }        /* directives */

/* ── Responsive ── */
@media (max-width: 768px) {
  body { grid-template-columns: 1fr; }

  .sidebar {
    position: static;
    height: auto;
    border-right: none;
    border-bottom: 1px solid var(--border);
    flex-direction: row;
    flex-wrap: wrap;
    padding: var(--space-2);
    gap: 0;
  }

  .logo {
    border-bottom: none;
    padding: var(--space-1) var(--space-3);
    margin-bottom: 0;
    width: 100%;
  }

  .nav-sep { display: none; }

  .sidebar a {
    padding: var(--space-1) var(--space-2);
    border-left: none;
    font-size: .8rem;
  }

  .sidebar a.active { background: var(--accent-soft); }

  main { padding: var(--space-4) var(--space-3) var(--space-6); }
}
"#;

// ── Main ─────────────────────────────────────────────────────────────

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let content_dir = if args.len() > 1 { &args[1] } else { "content/docs" };
    let output_dir = if args.len() > 2 { &args[2] } else { "dist" };

    let content_path = Path::new(content_dir);
    let output_path = Path::new(output_dir);

    let nav = build_nav(content_path);

    let page_slugs: Vec<String> = nav
        .iter()
        .filter_map(|item| match item {
            NavItem::Link { slug, .. } => Some(slug.clone()),
            _ => None,
        })
        .collect();

    let mut pages: Vec<Page> = Vec::new();
    for slug in &page_slugs {
        let mdx_path = content_path.join(format!("{}.mdx", slug));

        let raw = match fs::read_to_string(&mdx_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Warning: cannot read {}: {}", mdx_path.display(), e);
                continue;
            }
        };

        let (meta, body) = parse_frontmatter(&raw);
        let title = meta.get("title").cloned().unwrap_or_else(|| slug.clone());
        let description = meta.get("description").cloned().unwrap_or_default();

        let cleaned = strip_mdx(body);
        let body_html = markdown_to_html(&cleaned);

        let filename = if slug == "index" {
            "index.html".to_string()
        } else {
            format!("{}.html", slug.replace('/', "-"))
        };

        pages.push(Page {
            slug: slug.clone(),
            title,
            description,
            body_html,
            path: PathBuf::from(&filename),
        });
    }

    fs::create_dir_all(output_path).expect("Cannot create output directory");
    fs::write(output_path.join("style.css"), CSS).expect("Cannot write style.css");

    // Copy font files if they exist alongside the binary or in assets/fonts
    let fonts_dir = output_path.join("assets/fonts");
    fs::create_dir_all(&fonts_dir).ok();
    let font_files = [
        "IBMPlexSans-Regular.woff2",
        "IBMPlexSans-SemiBold.woff2",
        "IBMPlexSans-Bold.woff2",
        "SpaceMono-Regular.woff2",
        "SpaceMono-Bold.woff2",
    ];
    for font in &font_files {
        let src = Path::new("assets/fonts").join(font);
        if src.exists() {
            fs::copy(&src, fonts_dir.join(font)).ok();
        }
    }

    for (i, page) in pages.iter().enumerate() {
        let prev = if i > 0 { Some(&pages[i - 1]) } else { None };
        let next = if i + 1 < pages.len() { Some(&pages[i + 1]) } else { None };
        let html = render_page(page, &nav, prev, next);
        let out_file = output_path.join(&page.path);
        fs::write(&out_file, &html).unwrap_or_else(|_| panic!("Cannot write {}", out_file.display()));
    }

    println!("Built {} pages → {}/", pages.len(), output_dir);
    for page in &pages {
        println!("  {}", page.path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_parsing() {
        let input = "---\ntitle: Hello\ndescription: World\n---\n# Body";
        let (meta, body) = parse_frontmatter(input);
        assert_eq!(meta.get("title").unwrap(), "Hello");
        assert_eq!(meta.get("description").unwrap(), "World");
        assert_eq!(body, "# Body");
    }

    #[test]
    fn strip_callout() {
        let input = "<Callout type=\"info\">\nSome info here\n</Callout>";
        let result = strip_mdx(input);
        assert!(result.contains("> **ℹ Note**: Some info here"));
    }

    #[test]
    fn strip_cards() {
        let input = "<Cards>\n<Card title=\"Hello\" href=\"/docs/hello\" />\n</Cards>";
        let result = strip_mdx(input);
        assert!(result.contains("[Hello](/docs/hello)"));
    }

    #[test]
    fn markdown_headings() {
        let md = "# Title\n\nSome text\n\n## Subtitle\n";
        let html = markdown_to_html(md);
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<h2>Subtitle</h2>"));
    }

    #[test]
    fn markdown_code_block() {
        let md = "```rust\nlet x = 1;\n```\n";
        let html = markdown_to_html(md);
        assert!(html.contains("class=\"language-rust\""));
        // With syntax highlighting, `let` is wrapped in a span
        assert!(html.contains("<span class=\"kw\">let</span>"));
        assert!(html.contains("<span class=\"num\">1</span>"));
    }

    #[test]
    fn markdown_table() {
        let md = "| A | B |\n|---|---|\n| 1 | 2 |\n";
        let html = markdown_to_html(md);
        assert!(html.contains("<table>"));
        assert!(html.contains("<td>1</td>"));
    }

    #[test]
    fn html_escape_works() {
        assert_eq!(html_escape("<div>&"), "&lt;div&gt;&amp;");
    }

    #[test]
    fn meta_pages_parsing() {
        let json = r#"{ "title": "Docs", "pages": ["index", "---Start---", "install"] }"#;
        let pages = parse_meta_pages(json);
        assert_eq!(pages, vec!["index", "---Start---", "install"]);
    }
}
