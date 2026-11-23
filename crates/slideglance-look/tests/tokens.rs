//! The tokens against their one source: the 「색」 and 「치수」 tables of viewer.md (with the rows
//! of 「창 구성」, 「정보 쪽」, 「아이콘」 and 「위젯」 that give a value), read from the builder
//! checkout this workspace builds against, so a value changed on either side fails here.
//!
//! The builder is found through `cargo metadata`: the package `slideglance-model` lives at
//! `crates/slideglance-model` of the builder repository, which cargo checks out whole for the
//! pinned commit (in CI) or which the parent folder's patch points at (side by side).
#![cfg(not(target_arch = "wasm32"))]

#[path = "common/viewer_md.rs"]
mod viewer_md;

use egui::Color32;
use slideglance_look::IconSize;
use slideglance_look::palette::{DARK, LIGHT, MessageColors, Palette};
use slideglance_look::tokens::{
    CONTENT_WIDTH, DISABLED_OPACITY, LINE_WIDTH, NOTICE_WIDTH, PROSE_WIDTH, SELECTION_OPACITY,
    SIDE_GAP, SIDE_WIDTH, about, animations, backstage, button, dark_menu, dialog, dropdown,
    errors, field, icon, keys, menu, message, page, picker, popover, presenter, progress, recent,
    settings, show, slides, status, swatch, table, text, timeline, toolbar, window, zoom,
};
use viewer_md::viewer_md;

/// The tables of the section titled `heading` (`### 색`), each a list of rows of cells, the
/// header and the separator rows left out.
fn tables(doc: &str, heading: &str) -> Vec<Vec<Vec<String>>> {
    let start = doc
        .lines()
        .position(|l| l.trim() == heading)
        .unwrap_or_else(|| panic!("viewer.md has no section {heading}"));
    let mut tables = Vec::new();
    let mut current: Vec<Vec<String>> = Vec::new();
    for line in doc.lines().skip(start + 1) {
        if line.starts_with('#') {
            break;
        }
        if let Some(row) = line.trim().strip_prefix('|') {
            let cells: Vec<String> = row
                .trim_end_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            current.push(cells);
        } else if !current.is_empty() {
            tables.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tables.push(current);
    }
    // The header row and the `| --- |` row.
    tables
        .into_iter()
        .map(|t| t.into_iter().skip(2).collect())
        .collect()
}

/// The text of the section titled `heading`, up to the next heading.
fn section(doc: &str, heading: &str) -> String {
    let mut lines = doc.lines().skip_while(|l| l.trim() != heading);
    lines
        .next()
        .unwrap_or_else(|| panic!("viewer.md has no section {heading}"));
    lines
        .take_while(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The colours a cell writes, in order (`#E5E5E5`).
fn colors(cell: &str) -> Vec<Color32> {
    let mut out = Vec::new();
    let bytes = cell.as_bytes();
    for (i, _) in cell.match_indices('#') {
        let hex = cell.get(i + 1..i + 7).unwrap_or_default();
        let after = bytes.get(i + 7).copied().unwrap_or(b' ');
        if hex.len() == 6
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
            && !after.is_ascii_hexdigit()
        {
            let v = u32::from_str_radix(hex, 16).unwrap_or_default();
            let [_, r, g, b] = v.to_be_bytes();
            out.push(Color32::from_rgb(r, g, b));
        }
    }
    out
}

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// A place `[left, top, width, height]` as viewer.md writes it: `왼쪽 24, 위 112, 1513 × 851`.
fn place([left, top, width, height]: [f32; 4]) -> String {
    format!(
        "왼쪽 {}, 위 {}, {} × {}",
        number(left),
        number(top),
        number(width),
        number(height)
    )
}

/// `c` as viewer.md names white (「흰」), or what it is when it is not white.
fn white(c: Color32) -> String {
    if c == Color32::WHITE {
        "흰".into()
    } else {
        format!("`{}`", hex(c))
    }
}

/// `v` as viewer.md writes a number: `28`, `12.5`.
fn number(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// `v` as viewer.md writes a share: `35%`.
fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

/// Whether `text` holds `value` as a whole number or colour: not inside a longer one. A full
/// stop after it ends a sentence unless a digit follows.
fn holds(text: &str, value: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(value).any(|(i, _)| {
        let end = i + value.len();
        let before = i.checked_sub(1).map(|j| bytes[j]);
        let longer_before = before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'.');
        let longer_after = match bytes.get(end) {
            Some(b'.') => bytes.get(end + 1).is_some_and(u8::is_ascii_digit),
            Some(b) => b.is_ascii_alphanumeric(),
            None => false,
        };
        !longer_before && !longer_after
    })
}

/// The row of `table` whose first cells are `keys`, all its cells joined.
fn row(table: &[Vec<String>], keys: &[&str]) -> String {
    table
        .iter()
        .find(|r| {
            keys.iter()
                .enumerate()
                .all(|(i, k)| r.get(i).is_some_and(|c| c == k))
        })
        .unwrap_or_else(|| panic!("viewer.md has no row {keys:?}"))
        .join(" | ")
}

fn expect(failures: &mut Vec<String>, place: &str, text: &str, values: &[String]) {
    for v in values {
        if !holds(text, v) {
            failures.push(format!("{place}: viewer.md does not say {v}: {text}"));
        }
    }
}

/// The palette fields each row of 「색」 gives, in the order the row writes its values.
fn rows(p: &Palette) -> Vec<(&'static str, Vec<Color32>)> {
    vec![
        ("크롬", vec![p.chrome]),
        ("작업 영역", vec![p.workspace]),
        ("상태 표시줄", vec![p.status]),
        ("강조색", vec![p.accent]),
        ("강조색 연한 바탕", vec![p.accent_soft]),
        ("강조색 위 글자", vec![p.on_accent]),
        ("선택 색", vec![p.select]),
        ("글자", vec![p.ink, p.ink_2, p.ink_3]),
        ("노트 글자", vec![p.notes_ink]),
        ("패널 · 창", vec![p.panel, p.pane]),
        ("선", vec![p.line, p.line_soft]),
        ("포인터 아래 · 누름", vec![p.hover, p.pressed]),
        ("보기 단추 켜짐", vec![p.on, p.on_ink]),
        ("링크", vec![p.link]),
        ("제목 표시줄 검색", vec![p.search_ink]),
        ("흐린 글자 칸 테두리", vec![p.field_border_off]),
        ("오류 빨강", vec![p.error]),
        ("확인 초록", vec![p.ok]),
        (
            "테두리",
            vec![p.popover_border, p.field_border, p.check_border],
        ),
        ("행 포인터 아래", vec![p.menu_hover, p.row_hover]),
        ("확대/축소 막대", vec![p.zoom_track, p.zoom_thumb_border]),
        (
            "단축키 표",
            vec![
                p.keys_card_border,
                p.keys_row_line,
                p.keys_cap_fill,
                p.keys_cap_border,
            ],
        ),
        ("왼쪽 메뉴", vec![p.menu_fill, p.menu_separator]),
        ("진행 막대", vec![p.progress_track, p.progress_fill]),
        (
            "읽기용 보기 제목",
            vec![p.reading_title_fill, p.reading_title_ink],
        ),
        (
            "미리 보기",
            vec![
                p.slide_border,
                p.slide_pending,
                p.slide_pending_stripe,
                p.slide_label,
            ],
        ),
        ("숨긴 슬라이드 표시", vec![p.hidden_plate]),
        ("스크롤 막대", vec![p.scroll_thumb]),
    ]
}

fn names(c: &[Color32]) -> Vec<String> {
    c.iter().map(|c| hex(*c)).collect()
}

/// Every row of 「색」 is a palette field, and every field of a row has the row's light value in
/// [`LIGHT`] and its dark value in [`DARK`]; the two message bar tables are the bars of each.
#[test]
fn the_colour_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let tables = tables(&doc, "### 색");
    let mut failures = Vec::new();
    let tokens = &tables[0];
    let (light, dark) = (rows(&LIGHT), rows(&DARK));
    for r in tokens {
        let name = r[0].as_str();
        let Some(at) = light.iter().position(|(n, _)| *n == name) else {
            failures.push(format!("「색」 row {name} has no token"));
            continue;
        };
        for (theme, cell, want) in [
            ("밝게", &r[1], &light[at].1),
            ("어둡게", &r[2], &dark[at].1),
        ] {
            let doc_values = colors(cell);
            if doc_values != *want {
                failures.push(format!(
                    "「색」 {name} {theme}: viewer.md {:?}, tokens {:?}",
                    names(&doc_values),
                    names(want)
                ));
            }
        }
    }
    for (name, _) in &light {
        if !tokens.iter().any(|r| r[0] == *name) {
            failures.push(format!("token {name} has no 「색」 row"));
        }
    }
    for (table, p) in [(&tables[1], &LIGHT), (&tables[2], &DARK)] {
        let bars: [(&str, MessageColors); 3] = [
            ("정보", p.message_info),
            ("경고", p.message_warning),
            ("오류", p.message_error),
        ];
        assert_eq!(table.len(), bars.len(), "「색」 메시지 막대 rows");
        for (name, want) in bars {
            let r = table
                .iter()
                .find(|r| r[0] == name)
                .unwrap_or_else(|| panic!("「색」 메시지 막대 has no row {name}"));
            let doc_values: Vec<Color32> = r[1..].iter().flat_map(|c| colors(c)).collect();
            let tokens = vec![want.fill, want.border, want.text, want.icon];
            if doc_values != tokens {
                failures.push(format!(
                    "메시지 막대 {name}: viewer.md {:?}, tokens {:?}",
                    names(&doc_values),
                    names(&tokens)
                ));
            }
        }
    }
    let prose = section(&doc, "### 색");
    expect(
        &mut failures,
        "「색」 메시지 막대",
        &prose,
        &[
            format!("아이콘 {}", IconSize::S16.points()),
            format!("글자 크기는 {}", number(text::BODY)),
        ],
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The sizes, and the colours that are not in 「색」, against the rows of 「치수」, 「창 구성」,
/// 「정보 쪽」, 「아이콘」 and 「위젯」 that give them.
#[test]
fn the_size_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let mut failures = Vec::new();
    let sizes = &tables(&doc, "### 치수")[0];
    let checks: Vec<(&[&str], Vec<String>)> = vec![
        (
            &["창", "제목 표시줄 · 도구 막대"],
            vec![
                format!("0~{}", number(window::TITLE_BAR_HEIGHT)),
                format!(
                    "{}~{}",
                    number(window::TITLE_BAR_HEIGHT),
                    number(window::TITLE_BAR_HEIGHT + toolbar::TOOLBAR_HEIGHT)
                ),
                format!("높이 {}", number(toolbar::BUTTON_HEIGHT)),
                format!("글자 {}", number(text::BODY)),
                hex(LIGHT.chrome),
            ],
        ),
        (
            &["창", "제목 표시줄 단추"],
            vec![
                format!("왼쪽 {}", number(window::TITLE_BUTTONS_LEFT)),
                format!(
                    "{} × {}",
                    number(window::TITLE_BUTTON_WIDTH),
                    number(window::TITLE_BUTTON_HEIGHT)
                ),
                format!("아이콘 {}", IconSize::S16.points()),
                hex(LIGHT.ink_2),
            ],
        ),
        (
            &["창", "진행 막대"],
            vec![
                format!("{} × {}", number(progress::WIDTH), number(progress::HEIGHT)),
                format!("반지름 {}", progress::RADIUS),
                format!("안내 문구 아래 {}", number(progress::GAP)),
                hex(LIGHT.progress_track),
                hex(LIGHT.progress_fill),
            ],
        ),
        (
            &["창", "메시지 막대의 진행 막대"],
            vec![
                format!(
                    "{} × {}",
                    number(message::PROGRESS_WIDTH),
                    number(message::PROGRESS_HEIGHT)
                ),
                format!("반지름 {}", message::PROGRESS_RADIUS),
                format!("문구 뒤 {}", number(message::PROGRESS_GAP)),
                hex(LIGHT.progress_track),
                hex(LIGHT.select),
            ],
        ),
        (
            &["창", "슬라이드 목록"],
            vec![
                format!("너비 {}", number(window::SLIDE_LIST_WIDTH)),
                hex(LIGHT.panel),
            ],
        ),
        (
            &["창", "밝은 메뉴의 아이콘"],
            vec![
                format!("왼쪽 여백 {}", number(menu::LIGHT_PADDING.0)),
                format!("아이콘 {}", IconSize::S16.points()),
                format!("이름 사이 {}", number(menu::ICON_GAP)),
            ],
        ),
        (
            &["창", "애니메이션 번호 상자"],
            vec![
                format!("높이 {}", number(animations::TAG_HEIGHT)),
                format!("너비 {}", number(animations::TAG_MIN_WIDTH)),
                format!("{}씩", number(animations::TAG_DIGIT)),
                format!("글자 {}", number(animations::TAG_TEXT)),
                format!("둥근 모서리 {}", animations::TAG_RADIUS),
                format!("끝에서 {}", number(animations::TAG_OFFSET)),
                format!("상자 사이 {}", number(animations::TAG_GAP)),
                hex(animations::TAG_FILL),
                hex(animations::TAG_EDGE),
            ],
        ),
        (
            &["창", "애니메이션 창 줄"],
            vec![
                format!("높이 {}", number(animations::ROW_HEIGHT)),
                format!("단계 칸 {}", number(animations::STEP_WIDTH)),
                format!("아이콘 {}", number(animations::ROW_ICON)),
                format!("사이 {}", number(animations::ROW_GAP)),
                format!("글자 {}", number(animations::ROW_TEXT)),
                hex(animations::ENTRANCE),
                hex(animations::EMPHASIS),
                hex(animations::EXIT),
                hex(animations::PATH),
                hex(animations::OTHER),
            ],
        ),
        (
            &["창", "애니메이션 창 보존된 효과 표시"],
            vec![
                format!("글자 {}", number(animations::MARK_TEXT)),
                format!("좌우 여백 {}", number(animations::MARK_PAD)),
                format!("둥근 모서리 {}", animations::MARK_RADIUS),
                format!("이름 뒤 {}", number(animations::ROW_GAP)),
                hex(animations::MARK_INK),
                hex(animations::MARK_EDGE),
                hex(animations::MARK_FILL),
            ],
        ),
        (
            &["창", "슬라이드 목록 첫 미리 보기"],
            vec![
                format!("위 {}", number(slides::LIST_FIRST)),
                format!("위 {}", number(slides::SECTION_INSET)),
                format!("높이는 {}", number(slides::SECTION_HEIGHT)),
                format!("까지는 {}", number(slides::LIST_HEADER_GAP)),
                format!(
                    "위 {}",
                    number(slides::SECTION_INSET + slides::LIST_HEADER_GAP)
                ),
            ],
        ),
        (
            &["창", "발표자 노트 창 · 상태 표시줄"],
            vec![
                format!("923~{}", number(923.0 + window::NOTES_HEIGHT)),
                format!("973~{}", number(973.0 + status::STATUS_BAR_HEIGHT)),
                format!("노트 {}", number(text::NOTES)),
                format!("상태 표시줄 {}", number(text::STATUS)),
                format!("아이콘 {}", IconSize::S15.points()),
            ],
        ),
        (
            &["발표자 보기", "바탕, 글자, 구분선"],
            vec![hex(show::PRESENTER), hex(show::TEXT), hex(show::LINE)],
        ),
        (
            &["발표자 보기", "경과 시간, 일시 중지 · 다시 시작"],
            vec![number(show::CLOCK_TEXT), hex(show::CLOCK)],
        ),
        (
            &["발표자 보기", "「다음 슬라이드」"],
            vec![number(show::HEADING_TEXT), hex(show::TEXT)],
        ),
        (
            &["발표자 보기", "지금 슬라이드"],
            vec![place(presenter::CURRENT)],
        ),
        (
            &["발표자 보기", "다음 슬라이드"],
            vec![place(presenter::NEXT)],
        ),
        (
            &["발표자 보기", "이전 단추"],
            vec![place(presenter::PREVIOUS), hex(presenter::NAV_OFF)],
        ),
        (
            &["발표자 보기", "진행 막대"],
            vec![
                place(presenter::PROGRESS),
                hex(presenter::PROGRESS_TRACK),
                hex(presenter::PROGRESS_FILL),
            ],
        ),
        (
            &["발표자 보기", "세로 구분선"],
            vec![
                format!("왼쪽 {}", number(presenter::COLUMN_LINE[0])),
                format!("위 {}부터", number(presenter::COLUMN_LINE[1])),
            ],
        ),
        (
            &["발표자 보기", "가로 구분선"],
            vec![
                format!("위 {}", number(presenter::NOTES_LINE[1])),
                format!("왼쪽 {}부터", number(presenter::NOTES_LINE[0])),
            ],
        ),
        (
            &["발표자 보기", "발표자 노트"],
            vec![
                format!("왼쪽 {}", number(presenter::NOTES[0])),
                format!("오른쪽 여백 {}", number(presenter::NOTES_RIGHT)),
                format!("줄 간격 {}", number(presenter::NOTES_LINE_HEIGHT)),
            ],
        ),
        (
            &["발표자 보기", "노트 글자 크게 · 작게"],
            vec![
                format!("왼쪽 {}", number(presenter::NOTES_SIZE[0])),
                format!("위 {}", number(presenter::NOTES_SIZE[1])),
                format!("아이콘 {}", number(presenter::NOTES_SIZE_ICON)),
                hex(presenter::TOOL),
            ],
        ),
        (
            &["발표자 보기", "슬라이드 띠"],
            vec![
                format!("위 {}", number(presenter::STRIP_TOP)),
                format!(
                    "{} × {}",
                    number(presenter::STRIP_TILE[0]),
                    number(presenter::STRIP_TILE[1])
                ),
                format!("왼쪽 {}부터", number(presenter::STRIP_LEFT)),
                format!("간격 {}", number(presenter::STRIP_STEP)),
                hex(presenter::STRIP_BORDER),
                format!(
                    "`{}` {} 테두리",
                    hex(presenter::STRIP_CURRENT),
                    number(presenter::STRIP_CURRENT_WIDTH)
                ),
                format!("번호 {}", number(presenter::STRIP_NUMBER_TEXT)),
            ],
        ),
        (
            &[
                "발표자 보기",
                "위 도구(「쇼 마침」 · 「팁」 · 「화면 전환」 · 「슬라이드 쇼 사용」)",
            ],
            vec![
                format!("왼쪽 {}", number(presenter::TOP_LEFT)),
                format!("위 {}", number(presenter::TOP_TOP)),
                format!("아이콘 {}", number(presenter::TOP_ICON)),
                format!("이름 {}", number(presenter::TOP_TEXT)),
                hex(presenter::TOOL),
            ],
        ),
        (
            &["발표자 보기", "경과 시간, 일시 중지 · 다시 시작"],
            vec![
                format!("왼쪽 {}", number(presenter::TIMER_LEFT)),
                format!("글자 상자 위 {}", number(presenter::TIMER_TOP)),
                format!("아이콘 {}", number(presenter::TIMER_ICON)),
            ],
        ),
        (
            &["발표자 보기", "지금 시각"],
            vec![format!("오른쪽 끝 {}", number(presenter::CLOCK_RIGHT))],
        ),
        (
            &[
                "발표자 보기",
                "아래 도구(펜 · 레이저 포인터 · 슬라이드 확대 · 모든 슬라이드 보기 · 기타 슬라이드 쇼 옵션)",
            ],
            vec![
                format!("왼쪽 {}", number(presenter::TOOLS_LEFT)),
                format!("아이콘 {}", number(presenter::TOOLS_ICON)),
            ],
        ),
        (
            &["발표자 보기", "「일시 중지됨」"],
            vec![number(presenter::PAUSED_TEXT), hex(presenter::PAUSED)],
        ),
        (
            &["발표자 보기", "발표자 노트"],
            vec![number(show::NOTES_TEXT), hex(show::NOTES)],
        ),
        (
            &["슬라이드 쇼", "끝 화면 문구"],
            vec![
                format!("위 {}", number(show::END_TOP)),
                number(show::END_TEXT),
                hex(show::TEXT),
            ],
        ),
        (
            &["슬라이드 쇼", "모든 슬라이드"],
            vec![
                format!("위 {}", number(show::GRID_TOP)),
                format!("좌우 {}", number(show::GRID_SIDE)),
                format!(
                    "{} × {}",
                    number(show::GRID_TILE.x),
                    number(show::GRID_TILE.y)
                ),
                format!("가로 간격 {}", number(show::GRID_GAP_X)),
                format!("행 간격 {}", number(show::GRID_GAP_Y)),
                format!("사이 {}", number(show::GRID_HEADING_GAP)),
                format!("아래 {}", number(show::GRID_NUMBER_GAP)),
                format!("머리글 {}", number(show::GRID_HEADING)),
                format!("번호 {}", number(show::GRID_NUMBER)),
                hex(show::GRID_CURRENT),
                format!("{} 테두리", number(show::GRID_CURRENT_WIDTH)),
                format!("{}%", number(show::GRID_HIDDEN_OPACITY * 100.0)),
            ],
        ),
        (
            &["슬라이드 쇼", "펜 · 형광펜"],
            vec![
                format!(
                    "1152에 {}",
                    number((show::PEN_WIDTH * 1152.0 * 10.0).round() / 10.0)
                ),
                format!(
                    "폭 {} × 높이 {}",
                    number((show::HIGHLIGHTER_NIB.x * 1152.0 * 10.0).round() / 10.0),
                    number((show::HIGHLIGHTER_NIB.y * 1152.0 * 10.0).round() / 10.0)
                ),
                "`#FFFF00` 50%".to_owned(),
            ],
        ),
        (
            &["슬라이드 쇼", "레이저 포인터"],
            vec![
                format!("지름 {}", number(show::LASER_DIAMETER)),
                format!("선 {}", number(show::LASER_RING)),
                format!("{}까지", number(show::LASER_GLOW)),
                format!("{}%", number((show::LASER_CORE_WHITE * 100.0).round())),
            ],
        ),
        (
            &["슬라이드 쇼", "슬라이드 확대"],
            vec![
                format!("{}배", number(show::SLIDE_ZOOM)),
                format!("{}%", number(show::ZOOM_ARROW_STEP * 100.0)),
            ],
        ),
        (
            &["슬라이드 쇼", "펜 메뉴의 잉크 색"],
            vec![
                format!("지름 {}", number(show::SWATCH)),
                format!("간격 {}", number(show::SWATCH_GAP)),
                hex(show::SWATCH_EDGE),
                hex(show::SWATCH_CHOSEN),
            ],
        ),
        (
            &["발표자 보기", "메뉴"],
            vec![
                format!("너비 {} 이상", number(menu::DARK_MIN_WIDTH)),
                format!(
                    "{} × {}",
                    number(menu::DARK_PADDING.1),
                    number(menu::DARK_PADDING.0)
                ),
                hex(dark_menu::FILL),
                format!("테두리 `{}`", hex(dark_menu::BORDER)),
                format!("글자 {}", number(text::DARK_MENU)),
                hex(dark_menu::TEXT),
                format!("단축키 {}", number(text::DARK_MENU_SHORTCUT)),
                hex(dark_menu::SHORTCUT),
                format!("둥근 모서리 {}", menu::DARK_RADIUS),
            ],
        ),
        (
            &["창", "그리지 못한 슬라이드"],
            vec![
                format!("아이콘 {}", icon::S48),
                format!("사이 {}", number(slides::FAILED_GAP)),
                format!("제목 {}", number(slides::FAILED_TITLE)),
                format!("이유 {}", number(slides::FAILED_REASON)),
            ],
        ),
        (
            &["창", "오류 목록"],
            vec![
                format!("안내 문구 아래 {}", number(errors::GAP)),
                format!("너비 {} 상한", number(errors::WIDTH)),
                format!("둥근 모서리 {}", errors::RADIUS),
                format!(
                    "행 안쪽 {} × {}",
                    number(errors::ROW_PADDING.0),
                    number(errors::ROW_PADDING.1)
                ),
                format!(
                    "아이콘 {}와 문장 사이 {}",
                    IconSize::S15.points(),
                    number(errors::ICON_GAP)
                ),
                format!("문장 {}", number(errors::TEXT)),
                format!("위치 {}", number(errors::PLACE)),
            ],
        ),
        (
            &["창", "슬라이드 영역"],
            vec![format!("사방 여백 {}", number(slides::FIT_MARGIN))],
        ),
        (
            &["여러 슬라이드", "섹션 머리글"],
            vec![
                format!("왼쪽 {}", number(slides::SECTION_INSET)),
                number(slides::SECTION_TEXT),
                hex(LIGHT.slide_label),
            ],
        ),
        (
            &["여러 슬라이드", "미리 보기"],
            vec![
                format!("위 {}", number(slides::SORTER_TOP)),
                format!("{} ×", number(slides::SORTER_WIDTH)),
                format!("행 간격(위끝 사이) {}", number(slides::SORTER_ROW)),
                format!("사이가 {} 이상", number(slides::SORTER_GAP)),
                format!("테두리 1 `{}`", hex(LIGHT.slide_border)),
                format!("강조색 {}", number(slides::CHOSEN_WIDTH)),
            ],
        ),
        (
            &["여러 슬라이드", "번호"],
            vec![
                format!("미리 보기 아래 {}", number(slides::NUMBER_GAP)),
                number(slides::NUMBER_TEXT),
                hex(LIGHT.slide_label),
            ],
        ),
        (
            &["읽기용 보기", "제목 표시줄"],
            vec![
                format!("높이 {}", number(show::READING_TITLE_HEIGHT)),
                format!(
                    "창 단추 자리 {}에서 {}",
                    number(window::WINDOW_BUTTONS_WIDTH),
                    number(show::READING_TITLE_GAP)
                ),
                hex(LIGHT.reading_title_fill),
                format!(
                    "제목 {} `{}`",
                    number(text::LARGE),
                    hex(LIGHT.reading_title_ink)
                ),
            ],
        ),
        (&["읽기용 보기", "슬라이드"], vec![hex(show::BLACK)]),
        (
            &["읽기용 보기", "읽기 막대"],
            vec![
                format!("높이 {}", number(show::READING_BAR_HEIGHT)),
                format!("좌우 여백 {}", show::READING_BAR_MARGIN),
                format!("(사이 {})", number(show::READING_BAR_GAP)),
                hex(show::BLACK),
                format!(
                    "「슬라이드 n/N」 {} `{}`",
                    number(text::BODY),
                    hex(show::TEXT)
                ),
                format!(
                    "이름 {} `{}`",
                    number(text::DARK_TOOL),
                    hex(show::TOOL_TEXT)
                ),
                format!("단추 높이 {}", number(toolbar::BUTTON_HEIGHT)),
            ],
        ),
        (
            &[
                "발표자 보기",
                "위 도구(「쇼 마침」 · 「팁」 · 「화면 전환」 · 「슬라이드 쇼 사용」)",
            ],
            vec![
                format!("이름 {}", number(text::DARK_TOOL)),
                hex(show::TOOL_TEXT),
                format!("아이콘 {}", IconSize::S20.points()),
            ],
        ),
        (
            &["슬라이드 쇼", "자"],
            vec![
                format!("길이 슬라이드 높이의 {}배", number(show::RULER_LENGTH)),
                format!("두께 {}", percent(show::RULER_THICKNESS)),
                format!(
                    "두께의 {} · {} · {}를 긋고",
                    percent(show::RULER_MARKS[0]),
                    percent(show::RULER_MARKS[1]),
                    percent(show::RULER_MARKS[2])
                ),
                format!("두께의 {} 크기로 번호", percent(show::RULER_NUMBER)),
                format!("각도 글자는 두께의 {}", percent(show::RULER_ANGLE)),
                format!("슬라이드 높이의 {}", percent(show::RULER_REACH)),
                format!("거리는 {}°", number(show::RULER_MAGNET)),
                format!(
                    "`{}` {}",
                    hex(show::RULER_BODY),
                    percent(show::RULER_BODY_OPACITY)
                ),
                format!("`{}`", hex(show::RULER_INK)),
            ],
        ),
        (
            &["슬라이드 쇼", "쇼 도구 막대"],
            vec![format!(
                "포인터 아래 단추 `#FFFFFF` {}",
                percent(f32::from(show::TOOL_HOVER.a()) / 255.0)
            )],
        ),
        (
            &["찾기", "결과 글자, 지금 결과, 결과 수 배지"],
            vec![format!("선택 색 {}", percent(SELECTION_OPACITY))],
        ),
    ];
    let more: Vec<(&[&str], Vec<String>)> = vec![
        (
            &["설정 쪽", "왼쪽 메뉴"],
            vec![
                format!("너비 {}", number(backstage::MENU_WIDTH)),
                format!("위아래 여백 {}", number(backstage::MENU_PADDING)),
                format!("행 간격 {}", number(backstage::ROW_GAP)),
                format!(
                    "행 안쪽 여백 {} × {}",
                    number(backstage::ROW_PADDING.0),
                    number(backstage::ROW_PADDING.1)
                ),
                format!(
                    "아이콘 {}과 이름 사이 {}",
                    IconSize::S18.points(),
                    number(backstage::ICON_GAP)
                ),
                format!(
                    "양끝 여백 {} · 위아래 여백 {}",
                    number(backstage::SEPARATOR_MARGIN.0),
                    number(backstage::SEPARATOR_MARGIN.1)
                ),
                format!("`{}`", hex(LIGHT.menu_fill)),
                format!("글자 {}", number(backstage::TEXT)),
                format!("테두리 {}", number(backstage::CHOSEN_BORDER)),
                format!("`{}`", hex(LIGHT.menu_separator)),
            ],
        ),
        (
            &["정보 쪽", "키보드 바로 가기"],
            vec![
                format!("카드 사이 {}", number(keys::CARD_GAP)),
                format!(
                    "카드 안쪽 여백 {} × {}",
                    keys::CARD_PADDING.0,
                    keys::CARD_PADDING.1
                ),
                format!("둥근 모서리 {}", keys::CARD_RADIUS),
                format!(
                    "머리글 위 {} · 아래 {}",
                    number(keys::HEADING_ABOVE),
                    number(keys::HEADING_BELOW)
                ),
                format!("행 위아래 {}", number(keys::ROW_PADDING)),
                format!("이름과 키 사이 {}", number(keys::ROW_GAP)),
                format!(
                    "키 칸 좌우 {} · 둥근 모서리 {}",
                    number(keys::CAP_PADDING),
                    keys::CAP_RADIUS
                ),
                format!("`{}` 테두리", hex(LIGHT.keys_card_border)),
                format!("머리글 {} 굵게", number(keys::HEADING_SIZE)),
                format!("`{}`", hex(LIGHT.keys_row_line)),
                format!(
                    "`{}`에 `{}` 테두리",
                    hex(LIGHT.keys_cap_fill),
                    hex(LIGHT.keys_cap_border)
                ),
                format!("글자 {}", number(keys::CAP_TEXT)),
            ],
        ),
        (
            &["창", "상태 표시줄 확대/축소"],
            vec![
                format!("사이 {}", number(zoom::GAP)),
                format!(
                    "막대 {} × {}",
                    number(zoom::TRACK_WIDTH),
                    number(zoom::TRACK_HEIGHT)
                ),
                format!("손잡이 {}", number(zoom::THUMB)),
                format!("`{}`", hex(LIGHT.zoom_track)),
                format!("`{}` 테두리", hex(LIGHT.zoom_thumb_border)),
            ],
        ),
        (
            &["창", "상태 표시줄 보기 단추"],
            vec![
                format!(
                    "단추 {} × {}",
                    number(status::ICON_BUTTON_WIDTH),
                    number(status::SEGMENT_HEIGHT)
                ),
                format!("`{}`", hex(LIGHT.on)),
            ],
        ),
        (
            &["설정 쪽", "설정 그룹"],
            vec![
                format!("제목 {}", number(settings::GROUP_TITLE)),
                format!("제목 아래 {}", number(settings::GROUP_TITLE_GAP)),
                format!("그룹 아래 {}", number(settings::GROUP_GAP)),
                format!("너비 {}", number(settings::NUMBER_DROPDOWN_WIDTH)),
            ],
        ),
        (
            &["정보 쪽", "정보 카드"],
            vec![
                format!("로고 {}", number(about::LOGO)),
                format!("글 사이 {}", number(about::GAP)),
                format!(
                    "이름 {}(위 {}, 아래 {})",
                    number(about::NAME),
                    number(about::NAME_ABOVE),
                    number(about::NAME_BELOW)
                ),
                format!("이름 열 {}", number(about::FACT_LABEL)),
                format!(
                    "항목 간격 {} × {}",
                    number(about::FACT_GAP.0),
                    number(about::FACT_GAP.1)
                ),
                format!("목록 위 {}", number(about::FACTS_TOP)),
                format!("줄 위 {}", number(about::ACTIONS_TOP)),
            ],
        ),
        (
            &["정보 쪽", "단추"],
            vec![
                format!(
                    "글자 {}, 안쪽 여백 위아래 {} · 좌우 {}",
                    number(button::REGULAR.text),
                    number(button::REGULAR.padding.1),
                    number(button::REGULAR.padding.0)
                ),
                format!(
                    "글자 {}, 안쪽 여백 {} × {}",
                    number(button::LARGE.text),
                    number(button::LARGE.padding.1),
                    number(button::LARGE.padding.0)
                ),
                format!("테두리 {}", number(LINE_WIDTH)),
                format!("둥근 모서리 {}", button::RADIUS),
            ],
        ),
        (
            &["시작 쪽", "최근 목록"],
            vec![
                format!("위 {}", number(page::LIST_GAP)),
                format!(
                    "행 안쪽 여백 위아래 {} · 좌우 {}",
                    number(recent::ROW_PADDING.1),
                    number(recent::ROW_PADDING.0)
                ),
                format!("아래 선 {}", number(LINE_WIDTH)),
                format!(
                    "문장 위아래 {} · 좌우 {}",
                    number(recent::EMPTY_PADDING.1),
                    number(recent::EMPTY_PADDING.0)
                ),
                format!("머리글 {}, 행 {}", number(text::SMALL), number(text::LARGE)),
            ],
        ),
        (
            &["메뉴", "행"],
            vec![
                format!(
                    "안쪽 여백 {} × {}",
                    number(menu::LIGHT_PADDING.1),
                    number(menu::LIGHT_PADDING.0)
                ),
                format!("글자 {}", number(text::BODY)),
            ],
        ),
        (
            &["정보 쪽", "쪽 경로"],
            vec![
                format!("양쪽 {}", number(about::CRUMB_GAP)),
                format!("아래 {}", number(about::CRUMB_BELOW)),
                format!("`{}`", hex(LIGHT.link)),
            ],
        ),
        (
            &["정보 쪽", "라이선스 표"],
            vec![
                format!("머리글 위아래 {}", number(table::HEADER_PADDING)),
                format!("행 위아래 {}", number(table::ROW_PADDING)),
                format!("칸 좌우 {}", number(table::CELL_PADDING)),
                format!("라이선스 열 {}", percent(table::LICENSE_SHARE)),
                format!("쓰는 곳 열 {}", percent(table::USED_BY_SHARE)),
                format!("글자 {}", number(table::TEXT)),
            ],
        ),
        (
            &["설정", "글꼴 묶음 표"],
            vec![
                format!(
                    "글꼴 열 {} · 크기 열 {} · 상태 열 {}",
                    percent(table::FONT_SHARES[0]),
                    percent(table::FONT_SHARES[1]),
                    percent(table::FONT_SHARES[2])
                ),
                format!("진행 막대 너비 {}", number(table::FONT_PROGRESS_WIDTH)),
                format!("표시 뒤 {}", number(table::FONT_MARK_GAP)),
            ],
        ),
        (
            &["색", "색 칸"],
            vec![
                format!("{} × {}", number(swatch::SIDE), number(swatch::SIDE)),
                format!("칸 사이 {}", number(swatch::GAP)),
                format!("줄 사이 {}", number(swatch::ROW_GAP)),
                format!("{} 고리 {}", white(swatch::RING), number(swatch::RING_GAP)),
                format!("선택 색 고리 {}", number(swatch::RING_WIDTH)),
                format!("테두리 {}", number(swatch::BORDER_WIDTH)),
                format!("검정 {}", percent(f32::from(swatch::BORDER.a()) / 255.0)),
            ],
        ),
        (
            &["색 선택", "틀"],
            vec![
                format!("안쪽 너비 {}", number(picker::WIDTH)),
                format!("안쪽 여백 {}", number(f32::from(picker::MARGIN.left))),
                format!("줄 사이 {}", number(picker::ROW_GAP)),
            ],
        ),
        (
            &["색 선택", "채도와 밝기 사각형 · 색상 띠"],
            vec![
                format!(
                    "사각형 {} × {}",
                    number(picker::SQUARE.x),
                    number(picker::SQUARE.y)
                ),
                format!("띠 너비 {}", number(picker::STRIP_WIDTH)),
                format!("둘 사이 {}", number(picker::GAP)),
                format!("둥근 모서리 {}", picker::RADIUS),
                format!("반지름 {}의 고리", number(picker::MARKER)),
                format!(
                    "띠보다 {} 넓은 높이 {}의 막대",
                    number(picker::BAR_REACH),
                    number(picker::BAR)
                ),
                format!("{}색에 어두운 테두리", white(picker::MARKER_FILL)),
            ],
        ),
        (
            &["색 선택", "새 색과 「현재」"],
            vec![
                format!(
                    "{} × {}",
                    number(picker::SAMPLE.x),
                    number(picker::SAMPLE.y)
                ),
                format!("둥근 모서리 {}", picker::RADIUS),
                format!("아래 {}", number(picker::LABEL_GAP)),
                format!("이름 {}", number(picker::LABEL_TEXT)),
            ],
        ),
        (
            &["색 선택", "「16진수」와 빨강 · 녹색 · 파랑 칸"],
            vec![
                format!("「16진수」 칸 너비 {}", number(picker::HEX_WIDTH)),
                format!("채널 칸 너비 {}", number(picker::CHANNEL_WIDTH)),
            ],
        ),
        (
            &["색 선택", "그리는 텍스처와 화살표 키"],
            vec![
                format!("{} × {}", picker::SQUARE_PIXELS, picker::SQUARE_PIXELS),
                format!("텍스처 높이 {}", picker::STRIP_PIXELS),
                format!("채도나 밝기 {}", number(picker::KEY_STEP)),
                format!("색상 {}도", number(picker::HUE_STEP)),
            ],
        ),
    ];
    let checks: Vec<_> = checks.into_iter().chain(more).collect();
    for (keys, values) in &checks {
        expect(
            &mut failures,
            &format!("「치수」 {keys:?}"),
            &row(sizes, keys),
            values,
        );
    }

    let window_rows = &tables(&doc, "## 창 구성")[0];
    expect(
        &mut failures,
        "「창 구성」 도구 막대",
        &row(window_rows, &["도구 막대"]),
        &[
            format!("높이 {}", number(toolbar::TOOLBAR_HEIGHT)),
            format!("너비 {}", number(field::FIND_WIDTH)),
            format!("높이 {}", number(field::HEIGHT)),
        ],
    );
    expect(
        &mut failures,
        "「창 구성」 슬라이드 목록",
        &row(window_rows, &["슬라이드 목록"]),
        &[format!("너비 {}", number(window::SLIDE_LIST_WIDTH))],
    );
    expect(
        &mut failures,
        "「창 구성」 제목 표시줄",
        &row(window_rows, &["제목 표시줄"]),
        &[format!("0~{}", number(window::TITLE_BAR_HEIGHT))],
    );
    expect(
        &mut failures,
        "「창 구성」 메모 창",
        &row(window_rows, &["메모 창"]),
        &[format!("너비 {}", number(window::COMMENTS_WIDTH))],
    );
    expect(
        &mut failures,
        "「창 구성」 발표자 노트 창",
        &row(window_rows, &["발표자 노트 창"]),
        &[format!("923~{}", number(923.0 + window::NOTES_HEIGHT))],
    );
    expect(
        &mut failures,
        "「창 구성」 좁은 창",
        &section(&doc, "## 창 구성"),
        &[format!("너비 {}까지", number(field::FIND_NARROW))],
    );
    let pdf = &tables(&doc, "### PDF로 내보내기")[0];
    expect(
        &mut failures,
        "「PDF로 내보내기」 대화상자",
        &row(pdf, &["대화상자"]),
        &[format!("너비 {}", number(dialog::EXPORT_WIDTH))],
    );
    expect(
        &mut failures,
        "「PDF로 내보내기」 같은 이름",
        &row(pdf, &["같은 이름"]),
        &[format!("너비 {}", number(dialog::QUESTION_WIDTH))],
    );
    expect(
        &mut failures,
        "「창 구성」 숨긴 슬라이드",
        &section(&doc, "## 창 구성"),
        &[format!("불투명도 {}", percent(slides::HIDDEN_OPACITY))],
    );

    let page = &tables(&doc, "### 정보 쪽")[0];
    let widths: [(&str, f32); 4] = [
        ("내용 열(제목, 목록, 표, 단추 줄)", CONTENT_WIDTH),
        ("내용 열 안의 문단", PROSE_WIDTH),
        ("빈 상태와 오류 안내 문구", NOTICE_WIDTH),
        ("요약이나 미리 보기 열", SIDE_WIDTH),
    ];
    for (name, width) in widths {
        expect(
            &mut failures,
            &format!("「정보 쪽」 {name}"),
            &row(page, &[name]),
            &[format!("{} pt", number(width))],
        );
    }
    expect(
        &mut failures,
        "「정보 쪽」 요약이나 미리 보기 열",
        &row(page, &["요약이나 미리 보기 열"]),
        &[format!("간격 {} pt", number(SIDE_GAP))],
    );

    expect(
        &mut failures,
        "「아이콘」",
        &section(&doc, "### 아이콘"),
        &[format!("불투명도 {}", percent(DISABLED_OPACITY))],
    );

    let widgets = &tables(&doc, "### 위젯")[0];
    let widget_checks: Vec<(&str, Vec<String>)> = vec![
        ("색 칸 줄", vec![]),
        ("색 선택", vec![]),
        (
            "도구 막대 단추",
            vec![
                format!("아이콘 {}", IconSize::S20.points()),
                format!("높이 {}", number(toolbar::BUTTON_HEIGHT)),
                hex(LIGHT.on),
            ],
        ),
        (
            "상태 표시줄 칸과 상태 표시",
            vec![format!("아이콘 {}", IconSize::S15.points()), hex(LIGHT.on)],
        ),
        (
            "팝오버와 메뉴",
            vec![
                format!("테두리 `{}`", hex(LIGHT.popover_border)),
                format!("둥근 모서리 {}", popover::RADIUS),
            ],
        ),
        (
            "상태 표시의 팝오버",
            vec![
                format!("너비 {}", number(popover::REPORT_WIDTH)),
                format!(
                    "안쪽 여백 {} × {}",
                    number(popover::HEADER_PADDING.0),
                    number(popover::HEADER_PADDING.1)
                ),
                format!(
                    "안쪽 여백 {} × {}",
                    number(popover::ROW_PADDING.0),
                    number(popover::ROW_PADDING.1)
                ),
                format!(
                    "안쪽 여백 {} × {}",
                    number(popover::HINT_PADDING.0),
                    number(popover::HINT_PADDING.1)
                ),
                format!(
                    "글자 {}의 `{}`",
                    number(text::POPOVER_DETAIL),
                    hex(LIGHT.ink_3)
                ),
                format!("글자 {})", number(text::POPOVER_HINT)),
                format!("너비 {} 칸", number(popover::ARROW_COLUMN)),
                format!("아이콘 {}", IconSize::S12.points()),
                format!("칸 사이 {}", number(popover::ROW_GAP)),
                format!("`{}` 바탕", hex(LIGHT.pane)),
                format!("`{}`", hex(LIGHT.line_soft)),
            ],
        ),
        (
            "글자 칸",
            vec![
                format!("높이 {}", number(field::HEIGHT)),
                format!("테두리 `{}`", hex(LIGHT.field_border)),
                format!("`{}`", hex(LIGHT.field_border_off)),
            ],
        ),
        (
            "대화상자 글자 칸",
            vec![format!("높이 {}", number(field::DIALOG_HEIGHT))],
        ),
        (
            "드롭다운",
            vec![
                format!("높이 {}", number(dropdown::HEIGHT)),
                format!("둥근 모서리 {}", dropdown::RADIUS),
                format!("안쪽 여백 {}", number(dropdown::PADDING)),
                format!("아이콘 {}", IconSize::S12.points()),
                format!("상자 아래 {}", number(dropdown::LIST_GAP)),
            ],
        ),
        (
            "설정 행",
            vec![
                format!("설명 상한 {}", number(PROSE_WIDTH)),
                format!("값 열 {}", number(settings::SETTING_VALUE_WIDTH)),
            ],
        ),
    ];
    for (name, values) in &widget_checks {
        expect(
            &mut failures,
            &format!("「위젯」 {name}"),
            &row(widgets, &[name]),
            values,
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The clip colours of the animation timeline (viewer.md 「시간 막대」), each row's band and fill.
fn clip_rows() -> [(&'static str, &'static str, timeline::ClipColors); 6] {
    [
        ("나타내기", "--tl-entr", timeline::ENTRANCE),
        ("강조", "--tl-emph", timeline::EMPHASIS),
        ("끝내기", "--tl-exit", timeline::EXIT),
        ("이동 경로", "--tl-path", timeline::MOTION_PATH),
        ("보존된 효과", "--tl-kept", timeline::KEPT),
        ("화면 전환", "--tl-trans", timeline::TRANSITION),
    ]
}

/// The timeline tokens against viewer.md's 「시간 막대」 table.
#[test]
fn the_timeline_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let table = &tables(&doc, "### 시간 막대")[0];
    let mut failures = Vec::new();
    assert_eq!(table.len(), clip_rows().len(), "「시간 막대」 rows");
    for (name, _, tokens) in clip_rows() {
        let Some(r) = table.iter().find(|r| r[0] == name) else {
            failures.push(format!("「시간 막대」 has no row {name}"));
            continue;
        };
        let doc_values = [colors(&r[1]), colors(&r[2])].concat();
        if doc_values != [tokens.band, tokens.fill] {
            failures.push(format!(
                "「시간 막대」 {name}: viewer.md {:?}, tokens {:?}",
                names(&doc_values),
                names(&[tokens.band, tokens.fill])
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The timeline tokens against the editor's mockup, the source of their values: the `--tl-*`
/// variables of the page named by `SLIDEGLANCE_UI_MOCKUP`, or of the editor checkout beside
/// this repository's parent folder when it stands there.
#[test]
fn the_timeline_tokens_are_the_mockups() {
    let page = std::env::var_os("SLIDEGLANCE_UI_MOCKUP")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(3)
                .map(|root| root.join("slideglance-editor/docs/design/ui-mockup.html"))
        })
        .filter(|path| path.is_file());
    let Some(page) = page else {
        eprintln!("no ui-mockup.html: set SLIDEGLANCE_UI_MOCKUP to compare the timeline tokens");
        return;
    };
    let html = std::fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
    let variable = |name: &str| -> Vec<Color32> {
        let at = html
            .find(&format!("{name}:"))
            .unwrap_or_else(|| panic!("the mockup declares no {name}"));
        let end = html[at..].find(';').map_or(html.len(), |e| at + e);
        let value = html[at..end]
            .split(':')
            .nth(1)
            .unwrap_or_default()
            .trim()
            .to_uppercase();
        colors(&value)
    };
    for (name, var, tokens) in clip_rows() {
        assert_eq!(variable(var), vec![tokens.band], "{name}: {var}");
        assert_eq!(
            variable(&format!("{var}-bg")),
            vec![tokens.fill],
            "{name}: {var}-bg"
        );
    }
}

/// The animation display's tokens against the editor's mockup, where its frames draw them: the
/// order tag's box and colours and the pane row's sizes and class colours (`.va-tag`, `.va-row`,
/// `VA_COLORS` of the mockup's animation part).
#[test]
fn the_animation_tokens_are_the_mockups() {
    let page = std::env::var_os("SLIDEGLANCE_UI_MOCKUP")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(3)
                .map(|root| root.join("slideglance-editor/docs/design/ui-mockup.html"))
        })
        .filter(|path| path.is_file());
    let Some(page) = page else {
        eprintln!("no ui-mockup.html: set SLIDEGLANCE_UI_MOCKUP to compare the animation tokens");
        return;
    };
    let html = std::fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
    let rule = |selector: &str| -> String {
        let at = html
            .find(&format!("{selector} {{"))
            .unwrap_or_else(|| panic!("the mockup has no rule {selector}"));
        let end = html[at..].find('}').map_or(html.len(), |e| at + e);
        html[at..end].to_owned()
    };
    let px = |v: f32| format!("{}px", number(v));
    let tag = rule(".va-tag");
    let mut failures = Vec::new();
    for want in [
        format!("min-width: {}", px(animations::TAG_MIN_WIDTH)),
        format!("height: {}", px(animations::TAG_HEIGHT)),
        format!("font-size: {}", px(animations::TAG_TEXT)),
        format!("border-radius: {}", px(f32::from(animations::TAG_RADIUS))),
        format!(
            "border: 1px solid {}",
            hex(animations::TAG_EDGE).to_lowercase()
        ),
        format!("background: {}", hex(animations::TAG_FILL).to_lowercase()),
        format!("color: {}", hex(animations::TAG_INK).to_lowercase()),
    ] {
        if !tag.contains(&want) {
            failures.push(format!(".va-tag lacks `{want}`: {tag}"));
        }
    }
    let row = rule(".va-row");
    if !row.contains(&format!("height: {}", px(animations::ROW_HEIGHT))) {
        failures.push(format!(
            ".va-row's height is not {}",
            animations::ROW_HEIGHT
        ));
    }
    if !row.contains(&format!("font-size: {}", px(animations::ROW_TEXT))) {
        failures.push(format!(".va-row's text is not {}", animations::ROW_TEXT));
    }
    if !rule(".va-row .va-n").contains(&format!("width: {}", px(animations::STEP_WIDTH))) {
        failures.push("the step column is not the token's".to_owned());
    }
    if !rule(".va-row svg").contains(&format!("width: {}", px(animations::ROW_ICON))) {
        failures.push("the row icon is not the token's".to_owned());
    }
    for (class, color) in [
        ("entr", animations::ENTRANCE),
        ("emph", animations::EMPHASIS),
        ("exit", animations::EXIT),
        ("path", animations::PATH),
    ] {
        let want = format!("{class}: \"{}\"", hex(color).to_lowercase());
        if !html.contains(&want) {
            failures.push(format!("the mockup's class colour lacks {want}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
