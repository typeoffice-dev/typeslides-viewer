//! The tokens of the presentation's parts against their one source, viewer.md's 「치수」,
//! 「창 구성」 and 「모양」 tables and the mockup, read the way the look's token test reads its own:
//! the slide show, the presenter view, the slide previews, the animation timeline and pane, and
//! the window's slide list, notes pane and animation pane.
#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the token test reads colours as the look's own token test does"
)]

use crate::tables;
use crate::viewer_md;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use egui::Color32;
use tables::{colors, expect, hex, names, number, percent, place, row, section, tables};
use typecore_look::IconSize;
use typecore_look::palette::LIGHT;
use typecore_look::tokens::{dark, list, status, text};
use typeslides_panels::tokens::{animations, comments, presenter, show, slides, timeline, window};
use viewer_md::viewer_md;

/// The sizes and colours of the presentation's parts against the rows of 「치수」 and 「창 구성」
/// that give them.
#[test]
fn the_presentation_size_tokens_are_viewer_mds() {
    let doc = viewer_md();
    let mut failures = Vec::new();
    let sizes = &tables(&doc, "### 치수")[0];
    let checks: Vec<(&[&str], Vec<String>)> = vec![
        (
            &["창", "슬라이드 목록"],
            vec![
                format!("너비 {}", number(window::SLIDE_LIST_WIDTH)),
                hex(LIGHT.panel),
            ],
        ),
        (
            &["창", "메모 표식"],
            vec![
                format!(
                    "상자 {} × {}",
                    number(comments::MARKER_WIDTH),
                    number(comments::MARKER_HEIGHT)
                ),
                format!("둥근 모서리 {}", comments::MARKER_RADIUS),
                format!(
                    "{}~{} 사이에서 {} 내려간다",
                    number(comments::TAIL_LEFT),
                    number(comments::TAIL_RIGHT),
                    number(comments::TAIL)
                ),
                format!("왼쪽 {}에 상자 왼쪽", number(comments::PLACE_LEFT)),
                format!("아래 {}에 꼬리 끝", number(comments::PLACE_BELOW)),
                format!(
                    "오른쪽 {}, 위 {}씩",
                    number(comments::STACK_STEP_X),
                    number(comments::STACK_STEP_Y)
                ),
                format!("오른쪽 끝에서 {} 안쪽", number(comments::STACK_INSET)),
                hex(comments::FILL),
                hex(comments::EDGE),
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
                format!(
                    "번개 {} × {}",
                    number(animations::TAG_BOLT[0]),
                    number(animations::TAG_BOLT[1])
                ),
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
            &["창", "애니메이션 창 도형 머리글"],
            vec![
                format!("위 {}", number(animations::HEAD_ABOVE)),
                format!("높이 {}", number(animations::HEAD_HEIGHT)),
                format!("좌우 여백 {}", number(animations::HEAD_INSET)),
                format!("글자 {}", number(animations::HEAD_TEXT)),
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
            &["창", "슬라이드 목록에서 흐리게 그리는 슬라이드"],
            vec![format!("불투명도 {}", percent(slides::FAINT_OPACITY))],
        ),
        (
            &["창", "슬라이드 목록 색 점"],
            vec![
                format!("지름 {}", number(slides::DOT_SIDE)),
                format!("테 {}", number(slides::DOT_RING)),
                format!("아래끝에서 {}", number(slides::DOT_INSET)),
                format!("점 사이 {}", number(slides::DOT_GAP)),
                format!("검정 {}", percent(f32::from(slides::DOT_EDGE.a()) / 255.0)),
            ],
        ),
        (
            &["창", "슬라이드 목록 첫 미리 보기"],
            vec![
                format!("위 {}", number(slides::LIST_FIRST)),
                format!("위 {}", number(list::SECTION_INSET)),
                format!("높이는 {}", number(list::SECTION_HEIGHT)),
                format!("까지는 {}", number(slides::LIST_HEADER_GAP)),
                format!(
                    "위 {}",
                    number(list::SECTION_INSET + slides::LIST_HEADER_GAP)
                ),
            ],
        ),
        (
            &["창", "발표자 노트 창 · 상태 표시줄"],
            vec![
                format!("923~{}", number(923.0 + window::NOTES_HEIGHT)),
                format!("973~{}", number(973.0 + status::STATUS_BAR_HEIGHT)),
                format!("노트 {}", number(window::NOTES_TEXT)),
                format!("상태 표시줄 {}", number(text::STATUS)),
                format!("아이콘 {}", IconSize::S15.points()),
            ],
        ),
        (
            &["발표자 보기", "경과 시간, 일시 중지 · 다시 시작"],
            vec![number(show::CLOCK_TEXT), hex(show::CLOCK)],
        ),
        (
            &["발표자 보기", "「다음 슬라이드」"],
            vec![number(show::HEADING_TEXT), hex(dark::TEXT)],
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
                hex(dark::TEXT),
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
            &["창", "슬라이드 영역"],
            vec![format!("사방 여백 {}", number(slides::FIT_MARGIN))],
        ),
        (
            &["여러 슬라이드", "미리 보기"],
            vec![
                format!("위 {}", number(slides::SORTER_TOP)),
                format!("{} ×", number(slides::SORTER_WIDTH)),
                format!("행 간격(위끝 사이) {}", number(slides::SORTER_ROW)),
                format!("사이가 {} 이상", number(slides::SORTER_GAP)),
                format!("테두리 1 `{}`", hex(LIGHT.page_border)),
                format!("강조색 {}", number(slides::CHOSEN_WIDTH)),
            ],
        ),
        (
            &["창", "슬라이드 목록 움직임 표시"],
            vec![
                format!("왼쪽으로 {}", number(-slides::MOTION_MARK.x)),
                format!("아래로 {}", number(slides::MOTION_MARK.y)),
            ],
        ),
        (
            &["여러 슬라이드", "움직임 표시"],
            vec![format!("사이 {}", number(slides::MOTION_GAP))],
        ),
        (
            &["여러 슬라이드", "번호"],
            vec![
                format!("미리 보기 아래 {}", number(slides::NUMBER_GAP)),
                number(slides::NUMBER_TEXT),
                hex(LIGHT.page_label),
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
    ];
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
        "「창 구성」 슬라이드 목록",
        &row(window_rows, &["슬라이드 목록"]),
        &[format!("너비 {}", number(window::SLIDE_LIST_WIDTH))],
    );
    expect(
        &mut failures,
        "「창 구성」 발표자 노트 창",
        &row(window_rows, &["발표자 노트 창"]),
        &[format!("923~{}", number(923.0 + window::NOTES_HEIGHT))],
    );
    expect(
        &mut failures,
        "「창 구성」 숨긴 슬라이드",
        &section(&doc, "## 창 구성"),
        &[format!("불투명도 {}", percent(slides::HIDDEN_OPACITY))],
    );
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
/// variables of the editor's mockup ([`ui_mockup`]).
#[test]
fn the_timeline_tokens_are_the_mockups() {
    let page = ui_mockup();
    let html = fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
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

/// The editor's mockup: `TYPESLIDES_UI_MOCKUP`, else the editor's checkout beside this one in
/// the workspace, found from this crate up through its parent folders (a worktree stands deeper
/// than the checkout). A test that compares with it fails when neither is there: a comparison
/// that cannot run checks nothing.
fn ui_mockup() -> PathBuf {
    const PAGE: &str = "typeslides-editor/docs/design/ui-mockup.html";
    if let Some(page) = env::var_os("TYPESLIDES_UI_MOCKUP") {
        return PathBuf::from(page);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|folder| folder.join(PAGE))
        .find(|page| page.is_file())
        .unwrap_or_else(|| {
            panic!("no {PAGE} above this crate: set TYPESLIDES_UI_MOCKUP to the editor's mockup")
        })
}

/// The animation display's tokens against the editor's mockup, where its frames draw them: the
/// order tag's box and colours and the pane row's sizes and class colours (`.va-tag`, `.va-row`,
/// `VA_COLORS` of the mockup's animation part).
#[test]
fn the_animation_tokens_are_the_mockups() {
    let page = ui_mockup();
    let html = fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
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
    // The add list stands as tall as a row (EffectAddList draws it at the row's height).
    if !rule(".vae-add").contains(&format!("height: {}", px(animations::ROW_HEIGHT))) {
        failures.push("the add list is not a row's height".to_owned());
    }
    // A section's field and its label (EffectSettings draws them with these tokens).
    if !rule(".vae-field").contains(&format!("height: {}", px(animations::FIELD_HEIGHT))) {
        failures.push("a section field is not the token's height".to_owned());
    }
    if !rule(".vae-field").contains(&format!(
        "border-radius: {}",
        px(f32::from(animations::FIELD_RADIUS))
    )) {
        failures.push("a section field's corners are not the token's".to_owned());
    }
    if !rule(".vae-fold .vae-body label").contains(&format!(
        "margin: {} 0 {}",
        px(animations::LABEL_ABOVE),
        px(animations::LABEL_BELOW)
    )) {
        failures.push("a section label's space is not the tokens'".to_owned());
    }
    if !rule(".vae-fold .vae-check")
        .contains(&format!("margin-top: {}", px(animations::CHECK_ABOVE)))
    {
        failures.push("the space above a section's checkbox is not the token's".to_owned());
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
