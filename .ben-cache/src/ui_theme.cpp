#include "ben_common.hpp"

GraftTheme ui_theme__dark() {
  BEN_TRACE_FN("ui_theme__dark", "src/ui_theme.ben", 15);
  BEN_TRACE_LINE(16);
  return GraftTheme{true, ui__rgb(static_cast<int64_t>(30LL), static_cast<int64_t>(30LL), static_cast<int64_t>(32LL)), ui__rgb(static_cast<int64_t>(38LL), static_cast<int64_t>(38LL), static_cast<int64_t>(40LL)), ui__rgb(static_cast<int64_t>(58LL), static_cast<int64_t>(58LL), static_cast<int64_t>(62LL)), ui__rgb(static_cast<int64_t>(245LL), static_cast<int64_t>(245LL), static_cast<int64_t>(247LL)), ui__rgb(static_cast<int64_t>(156LL), static_cast<int64_t>(156LL), static_cast<int64_t>(162LL)), ui__rgb(static_cast<int64_t>(142LL), static_cast<int64_t>(142LL), static_cast<int64_t>(147LL)), ui__rgb(static_cast<int64_t>(48LL), static_cast<int64_t>(209LL), static_cast<int64_t>(88LL)), ui__rgb(static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL))};
}

GraftTheme ui_theme__light() {
  BEN_TRACE_FN("ui_theme__light", "src/ui_theme.ben", 28);
  BEN_TRACE_LINE(29);
  return GraftTheme{false, ui__rgb(static_cast<int64_t>(242LL), static_cast<int64_t>(242LL), static_cast<int64_t>(247LL)), ui__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)), ui__rgb(static_cast<int64_t>(216LL), static_cast<int64_t>(216LL), static_cast<int64_t>(222LL)), ui__rgb(static_cast<int64_t>(28LL), static_cast<int64_t>(28LL), static_cast<int64_t>(30LL)), ui__rgb(static_cast<int64_t>(99LL), static_cast<int64_t>(99LL), static_cast<int64_t>(102LL)), ui__rgb(static_cast<int64_t>(142LL), static_cast<int64_t>(142LL), static_cast<int64_t>(147LL)), ui__rgb(static_cast<int64_t>(36LL), static_cast<int64_t>(138LL), static_cast<int64_t>(61LL)), ui__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(122LL), static_cast<int64_t>(255LL))};
}

GraftTheme ui_theme__for_mode(bool is_dark) {
  BEN_TRACE_FN("ui_theme__for_mode", "src/ui_theme.ben", 41);
  BEN_TRACE_LINE(42);
  if (is_dark) {
    return ui_theme__dark();
  }
  BEN_TRACE_LINE(44);
  return ui_theme__light();
}

