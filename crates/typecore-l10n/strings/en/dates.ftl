# A date as the recent list writes it, relative to now (Localizer::relative_date). `$meridiem` is
# 0 before noon and 1 from noon; `$hour` is 1 to 12; `$minute` is two digits.

date-today = Today { $hour }:{ $minute } { $meridiem ->
    [0] AM
   *[1] PM
}
date-yesterday = Yesterday
date-this-year = { $month ->
    [1] Jan
    [2] Feb
    [3] Mar
    [4] Apr
    [5] May
    [6] Jun
    [7] Jul
    [8] Aug
    [9] Sep
    [10] Oct
    [11] Nov
   *[12] Dec
} { $day }
date-earlier = { $month ->
    [1] Jan
    [2] Feb
    [3] Mar
    [4] Apr
    [5] May
    [6] Jun
    [7] Jul
    [8] Aug
    [9] Sep
    [10] Oct
    [11] Nov
   *[12] Dec
} { $day }, { NUMBER($year, useGrouping: "false") }
