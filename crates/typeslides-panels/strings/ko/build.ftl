# The deck that did not build: the slide area's list of errors (viewer.md 「빌드와 오류」 빌드하지
# 못함). Each error is one sentence chosen by its diagnostic code ($code), which may count what the
# diagnostic names ($count), never the builder's own text, and where it stands: the slide and the
# element by its words or by its area ($area).

viewer-diagnostic = { $code ->
    [syntax] 원문에 문법 오류가 있습니다.
    [module-unresolved] 가져오는 모듈을 찾을 수 없습니다.
    [component-unknown] 알 수 없는 컴포넌트를 썼습니다.
    [prop-unknown] 컴포넌트에 없는 속성을 썼습니다.
    [prop-conflict] 함께 쓸 수 없는 속성을 같이 썼습니다.
    [value-invalid] 속성의 값이 맞지 않습니다.
    [child-not-allowed] 이 자리에 둘 수 없는 요소가 있습니다.
    [child-ambiguous] 어느 자리의 요소인지 알 수 없습니다.
    [child-count] 요소의 개수가 맞지 않습니다.
    [text-not-allowed] 글자를 둘 수 없는 곳에 글자가 있습니다.
    [unit-missing] 값에 단위가 없습니다.
    [unit-invalid] 값의 단위가 맞지 않습니다.
    [value-range] 값이 허용 범위를 벗어났습니다.
    [enum-invalid] 고를 수 있는 값이 아닙니다.
    [colour-invalid] 색 값을 읽을 수 없습니다.
    [required-missing] 꼭 필요한 속성이 없습니다.
    [adjust-partial] 도형 조정값 일부만 지정했습니다.
    [adjust-unknown] 도형에 없는 조정값을 썼습니다.
    [layout-unknown] 없는 슬라이드 레이아웃을 썼습니다.
    [placeholder-unpaired] 레이아웃에 짝이 없는 개체 틀이 있습니다.
    [key-duplicate] 같은 키를 두 요소에 썼습니다.
    [reference-dangling] 없는 요소를 가리킵니다.
    [chart-range-outside] 차트 범위가 데이터를 벗어났습니다.
    [asset-missing] 프레젠테이션에 없는 파일을 씁니다.
    [preserved-invalid] 보존한 내용을 읽을 수 없습니다.
    [part-invalid] 슬라이드의 내용을 읽을 수 없습니다.
    [library-invalid] 라이브러리를 읽을 수 없습니다.
    [design-unknown] 없는 디자인을 썼습니다.
    [design-alias] 디자인을 다른 이름으로 썼습니다.
    [design-content-hidden] 내용 { $count }개가 이 디자인에 표시되지 않습니다.
    [design-needs-contract] 이 디자인을 쓰려면 컴포넌트를 갱신해야 합니다.
    [frame-in-box] 배치 상자 안의 요소에 위치를 지정했습니다.
    [layout-estimated] 배치를 어림잡아 계산했습니다.
    [layout-overflow] 내용이 상자를 넘칩니다.
    [layout-off-slide] 요소가 슬라이드 밖에 있습니다.
    [layout-overlap] 요소가 서로 겹칩니다.
    [gap-below-limit] 배치의 간격이 너무 작아 항목의 순서가 뒤바뀝니다.
    [layout-items-overflow] 항목이 배치를 넘칩니다.
    [layout-items-shrunk] 공간이 모자라 항목이 줄어들었습니다.
    [font-substituted] 지정한 글꼴이 없어 다른 글꼴로 그립니다.
    [density] 슬라이드에 내용이 너무 많습니다.
    [style-divergent] 서식이 다른 슬라이드와 다릅니다.
    [override-redundant] 이미 같은 값인 서식을 다시 지정했습니다.
    [hex-theme] 테마 색 대신 색 값을 직접 썼습니다.
    [contrast-low] 글자와 배경의 대비가 낮습니다.
    [contrast-theme-slot] 테마 색 조합의 대비가 낮습니다.
    [letter-spacing-cjk] 한중일 글자의 자간이 맞지 않습니다.
    [line-pitch-tight] 줄 간격이 너무 좁습니다.
    [alignment-drift] 요소의 정렬이 조금 어긋났습니다.
    [size-unanchored] 글자 크기가 정해진 크기에 맞지 않습니다.
    [repetition-run] 같은 형태의 슬라이드가 너무 많이 이어집니다.
    [rhythm-breathing-dense] 쉬어 가는 슬라이드 없이 빽빽한 슬라이드가 이어집니다.
    [plan-invalid] 계획 파일을 읽을 수 없습니다.
    [plan-slide-missing] 계획에 있는 슬라이드가 없습니다.
    [plan-slide-unplanned] 계획에 없는 슬라이드가 있습니다.
    [plan-title-mismatch] 슬라이드 제목이 계획과 다릅니다.
    [morph-unpaired] 모핑할 짝이 없는 요소가 있습니다.
    [deck-types-stale] 원문의 형식 정의가 오래되었습니다.
    [alt-text-missing] 그림에 대체 텍스트가 없습니다.
    [slide-title-missing] 슬라이드에 제목이 없습니다.
    [slide-title-duplicate] 같은 제목의 슬라이드가 있습니다.
    [reading-order] 읽는 순서가 보이는 순서와 다릅니다.
    [table-header-missing] 표에 머리글 행이 없습니다.
    [comparison-unequal] 비교하는 항목의 분량이 다릅니다.
    [focus-competing] 눈에 띄는 요소가 여럿이라 초점이 흩어집니다.
    [term-variant] 같은 용어를 다르게 썼습니다.
    [term-translation] 용어의 번역이 용어집과 다릅니다.
    [term-spelling-split] 같은 용어의 표기가 나뉘었습니다.
    [glossary-invalid] 용어집을 읽을 수 없습니다.
    [data-missing] 데이터 파일이 없습니다.
    [data-format] 데이터 파일의 형식을 읽을 수 없습니다.
    [data-encoding] 데이터 파일의 인코딩을 읽을 수 없습니다.
    [data-ref-invalid] 데이터를 가리키는 위치가 맞지 않습니다.
    [data-column-missing] 데이터에 없는 열을 씁니다.
    [data-value-missing] 데이터에 빈 값이 있습니다.
    [data-value-error] 데이터에 오류 값이 있습니다.
    [data-type] 데이터 값의 종류가 맞지 않습니다.
    [footnote-unplaced] 각주를 둘 곳이 없습니다.
    [agenda-highlight-unknown] 목차에서 강조할 항목이 없습니다.
    [translation-missing] 번역이 없습니다.
    [translation-stale] 번역이 원문보다 오래되었습니다.
    [override-unresolved] 변형의 덮어쓰기 대상을 찾을 수 없습니다.
    [variant-invalid] 문서 변형을 읽을 수 없습니다.
    [library-update-available] 라이브러리의 새 버전이 있습니다.
    [library-version-unknown] 없는 라이브러리 버전을 지정했습니다.
    [library-text-missing] 라이브러리 컴포넌트의 문구가 없습니다.
    [kit-invalid] 키트를 읽을 수 없습니다.
    [batch-invalid] 일괄 생성 설정이 프레젠테이션이나 데이터와 맞지 않습니다.
    [batch-value-type] 일괄 생성 행의 값이 변수와 맞지 않습니다.
    [batch-name-duplicate] 일괄 생성 행 두 개가 같은 파일 이름을 만듭니다.
    [batch-range-below] 일괄 생성 범위 바로 아래에 값이 있습니다.
    [lint-import-scope] 가져올 수 없는 모듈을 가져옵니다.
    [lint-statement-subset] 원문에 쓸 수 없는 문장 형식이 있습니다.
    [lint-expression-subset] 원문에 쓸 수 없는 식 형식이 있습니다.
    [lint-convenience-first] 간편 컴포넌트로 쓸 수 있는 내용입니다.
    [lint-library-first] 라이브러리 컴포넌트로 쓸 수 있는 내용입니다.
    [lint-map-key] 목록으로 만든 요소에 키가 없습니다.
    [import-renamed] 예전 이름의 패키지를 가져옵니다.
   *[other] 원문에 문제가 있습니다.
}
viewer-element-area = { $area ->
    [slide] 슬라이드
    [shape] 도형
    [drawing] 그림
    [text] 텍스트
    [table] 표
    [theme] 테마
    [timing] 애니메이션
    [media] 미디어
    [chart] 차트
    [diagram] 다이어그램
    [math] 수식
    [revision] 변경 내용
   *[other] 요소
}
