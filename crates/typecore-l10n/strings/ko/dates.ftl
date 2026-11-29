# A date as the recent list writes it, relative to now (Localizer::relative_date). `$meridiem` is
# 0 before noon and 1 from noon; `$hour` is 1 to 12; `$minute` is two digits.

date-today = 오늘 { $meridiem ->
    [0] 오전
   *[1] 오후
} { $hour }:{ $minute }
date-yesterday = 어제
date-this-year = { $month }월 { $day }일
date-earlier = { NUMBER($year, useGrouping: "false") }년 { $month }월 { $day }일
