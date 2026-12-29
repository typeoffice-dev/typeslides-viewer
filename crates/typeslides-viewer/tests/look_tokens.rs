//! The look's tokens against their one source: the 「색」 and 「치수」 tables of viewer.md (with
//! the rows of 「창 구성」, 「정보 쪽」, 「아이콘」 and 「위젯」 that give a value), read from the
//! builder checkout this workspace builds against (`support/viewer_md.rs`), so a value changed
//! on either side fails here.
#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the token test reads the look's colours to compare them with the document's"
)]

use crate::tables;
use crate::viewer_md;

use egui::Color32;
use tables::{colors, expect, hex, names, number, percent, row, section, tables, white};
use typecore_look::IconSize;
use typecore_look::palette::{DARK, DARK_BEHIND, LIGHT, LIGHT_BEHIND, MessageColors, Palette};
use typecore_look::tokens::{
    CONTENT_WIDTH, DISABLED_OPACITY, LINE_WIDTH, NOTICE_WIDTH, PROSE_WIDTH, SELECTION_OPACITY,
    SIDE_GAP, SIDE_WIDTH, about, backstage, behind, button, dark, dark_menu, dialog, dropdown,
    errors, field, icon, keys, list, menu, message, page, picker, popover, preview, progress,
    recent, settings, status, swatch, table, text, toolbar, touch, unshown, window, zoom,
};
use typeslides_panels::tokens::touch as strip;
use viewer_md::viewer_md;

/// The palette fields each row of 「색」 gives, in the order the row writes its values: of the
/// theme's palette `p` and of the one of a window behind another.
fn rows(p: &Palette, behind: &Palette) -> Vec<(&'static str, Vec<Color32>)> {
    vec![
        ("크롬", vec![p.chrome]),
        ("뒤에 있는 창의 크롬", vec![behind.chrome]),
        ("작업 영역", vec![p.workspace]),
        ("상태 표시줄", vec![p.status]),
        ("강조색", vec![p.accent]),
        ("강조색 연한 바탕", vec![p.accent_soft]),
        ("강조색 위 글자", vec![p.on_accent]),
        ("선택 색", vec![p.select]),
        ("글자", vec![p.ink, p.ink_2, p.ink_3]),
        ("노트 글자", vec![p.notes_ink]),
        ("패널 · 창", vec![p.panel, p.pane]),
        ("대화상자 본문", vec![p.dialog]),
        ("절 머리글", vec![p.section_band]),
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
                p.page_border,
                p.page_pending,
                p.page_pending_stripe,
                p.page_label,
            ],
        ),
        ("숨긴 슬라이드 표시", vec![p.hidden_plate]),
        (
            "갤러리 칸",
            vec![
                p.gallery_tile,
                p.gallery_tile_border,
                p.gallery_picture_border,
            ],
        ),
        ("갤러리 머리글", vec![p.gallery_band, p.gallery_band_line]),
        ("스크롤 막대", vec![p.scroll_thumb]),
        ("창 스크롤 막대", vec![p.pane_scroll_thumb]),
        (
            "그릴 수 없는 그림",
            vec![p.unshown_border, p.unshown_icon, p.unshown_ink],
        ),
    ]
}

/// Every row of 「색」 is a palette field, and every field of a row has the row's light value in
/// [`LIGHT`] and its dark value in [`DARK`]; the two message bar tables are the bars of each.
#[test]
fn the_colour_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let tables = tables(&doc, "### 색");
    let mut failures = Vec::new();
    let tokens = &tables[0];
    let (light, dark) = (rows(&LIGHT, &LIGHT_BEHIND), rows(&DARK, &DARK_BEHIND));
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
            &["창", "뒤에 있는 창의 제목 표시줄 · 도구 막대"],
            vec![
                hex(LIGHT_BEHIND.chrome),
                format!("이름과 아이콘 불투명도 {}", percent(behind::OPACITY)),
                format!(
                    "문서 이름과 저장 상태 불투명도 {}",
                    percent(behind::TITLE_OPACITY)
                ),
            ],
        ),
        (
            &["창", "그릴 수 없는 그림"],
            vec![
                format!("테두리 {}", number(unshown::BORDER_WIDTH)),
                format!(
                    "왼쪽 위에서 {} 안쪽에 아이콘 {}",
                    number(unshown::INSET),
                    number(unshown::ICON)
                ),
                format!("왼쪽에서 {}부터", number(unshown::WORDS_LEFT)),
                format!("오른쪽 {}를 남기고", number(unshown::WORDS_RIGHT)),
                format!("글자 {}", number(unshown::WORDS_SIZE)),
                hex(LIGHT.unshown_ink),
                format!("줄 간격 {}", number(unshown::WORDS_LINE)),
                hex(LIGHT.unshown_border),
                hex(LIGHT.unshown_icon),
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
            &["창", "메시지 막대 아래의 쪽"],
            vec![
                format!("막대 아래끝에서 {} 아래", number(message::PAGE_GAP)),
                format!("막대 높이가 {}이면", number(message::HEIGHT)),
                format!("{} 아래다", number(message::HEIGHT + message::PAGE_GAP)),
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
            &["발표자 보기", "바탕, 글자, 구분선"],
            vec![hex(dark::PANEL), hex(dark::TEXT), hex(dark::LINE)],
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
                format!("사이 {}", number(preview::FAILED_GAP)),
                format!("제목 {}", number(preview::FAILED_TITLE)),
                format!("이유 {}", number(preview::FAILED_REASON)),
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
            &["여러 슬라이드", "섹션 머리글"],
            vec![
                format!("왼쪽 {}", number(list::SECTION_INSET)),
                number(list::SECTION_TEXT),
                hex(LIGHT.page_label),
            ],
        ),
        (
            &["읽기용 보기", "제목 표시줄"],
            vec![
                format!("높이 {}", number(dark::TITLE_HEIGHT)),
                format!(
                    "창 단추 자리 {}에서 {}",
                    number(window::WINDOW_BUTTONS_WIDTH),
                    number(dark::TITLE_GAP)
                ),
                hex(LIGHT.reading_title_fill),
                format!(
                    "제목 {} `{}`",
                    number(text::LARGE),
                    hex(LIGHT.reading_title_ink)
                ),
            ],
        ),
        (&["읽기용 보기", "슬라이드"], vec![hex(dark::BLACK)]),
        (
            &["읽기용 보기", "읽기 막대"],
            vec![
                format!("높이 {}", number(dark::BAR_HEIGHT)),
                format!("좌우 여백 {}", dark::BAR_MARGIN),
                format!("(사이 {})", number(dark::BAR_GAP)),
                hex(dark::BLACK),
                format!(
                    "「슬라이드 n/N」 {} `{}`",
                    number(text::BODY),
                    hex(dark::TEXT)
                ),
                format!(
                    "이름 {} `{}`",
                    number(text::DARK_TOOL),
                    hex(dark::TOOL_TEXT)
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
                hex(dark::TOOL_TEXT),
                format!("아이콘 {}", IconSize::S20.points()),
            ],
        ),
        (
            &["슬라이드 쇼", "쇼 도구 막대"],
            vec![format!(
                "포인터 아래 단추 `#FFFFFF` {}",
                percent(f32::from(dark::TOOL_HOVER.a()) / 255.0)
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
                format!("로고 아래 {}", number(about::PHONE_GAP)),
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

    let columns = &tables(&doc, "### 대화상자 치수")[0];
    expect(
        &mut failures,
        "「대화상자 치수」 이름과 칸",
        &row(columns, &["이름과 칸"]),
        &[
            format!("이름 열 {} pt", number(dialog::LABEL_WIDTH)),
            format!("사이 {} pt", number(dialog::COLUMN_GAP)),
            format!("행 사이 {} pt", number(dialog::ROW_GAP)),
        ],
    );
    expect(
        &mut failures,
        "「대화상자 치수」 안내 문장",
        &row(columns, &["안내 문장"]),
        &[format!("{} pt", number(dialog::HINT_TEXT))],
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
                format!(
                    "너비 {}(아이콘 좌우 {})",
                    number(f32::from(IconSize::S20.points()) + toolbar::PADDING * 2.0),
                    number(toolbar::PADDING)
                ),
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
            vec![
                format!("높이 {}", number(field::DIALOG_HEIGHT)),
                format!("아이콘 {}", button::FIELD.icon.points()),
                format!("화살표 {}", IconSize::S12.points()),
            ],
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
                format!("설명과 값 사이가 {}", number(settings::STACKED_GAP)),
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

/// The sizes of touch input against the first table of 「터치 치수」: every row gives a token.
#[test]
fn the_touch_size_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let mut failures = Vec::new();
    let sizes = &tables(&doc, "### 터치 치수")[0];
    let points = |v: f32| format!("{} pt", number(v));
    let [low, standard, high] = touch::STATUS_HEIGHTS.map(points);
    let checks: Vec<(&str, Vec<String>)> = vec![
        ("터치 목표", vec![points(touch::TARGET)]),
        ("목표 간격", vec![points(touch::GAP)]),
        (
            "터치 확인란",
            vec![
                points(touch::CHECK),
                format!("둥근 모서리 {}", touch::CHECK_RADIUS),
                format!("켠 표시의 아이콘 {}", IconSize::S16.points()),
                format!("상자 뒤 {}", number(touch::CHECK_GAP)),
                format!("너비 {}인 열", number(touch::TARGET)),
                format!("그 열 뒤 {}", number(settings::COLUMN_GAP)),
            ],
        ),
        ("터치 도구 막대", vec![points(touch::BAR)]),
        (
            "터치 상태 표시줄",
            vec![
                format!("{standard}(보통)"),
                format!("작게 {low}"),
                format!("크게 {high}"),
            ],
        ),
        (
            "슬라이드 띠",
            vec![
                points(strip::STRIP),
                format!(
                    "미리 보기 {} × {}",
                    number(strip::STRIP_PREVIEW.x),
                    number(strip::STRIP_PREVIEW.y)
                ),
                format!("미리 보기 사이 {}", number(strip::STRIP_GAP)),
                format!(
                    "안쪽 여백 {} × {}",
                    number(strip::STRIP_INSET.y),
                    number(strip::STRIP_INSET.x)
                ),
            ],
        ),
        (
            "가장자리 여백",
            vec![
                points(touch::MARGIN),
                format!("위는 {}", page::NARROW_PAGE_MARGIN.top),
                format!("아래는 {}", page::NARROW_PAGE_MARGIN.bottom),
            ],
        ),
        (
            "휴대폰 슬라이드 여백",
            vec![points(touch::PHONE_PAGE_MARGIN)],
        ),
    ];
    for (name, values) in &checks {
        expect(&mut failures, name, &row(sizes, &[name]), values);
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let rows: Vec<&str> = sizes.iter().map(|r| r[0].as_str()).collect();
    let tokens: Vec<&str> = checks.iter().map(|(name, _)| *name).collect();
    assert_eq!(rows, tokens, "the table's rows and the tokens");
}
