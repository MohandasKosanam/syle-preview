#include <stdint.h>

int64_t syle_ext_turn(int64_t a) {
    return 3 * a - 7;
}

int64_t syle_ext_five(int64_t a, int64_t b, int64_t c, int64_t d, int64_t e) {
    return a - 3 * b + 5 * c - 7 * d + 11 * e;
}

int64_t syle_ext_eight(
    int64_t a, int64_t b, int64_t c, int64_t d, int64_t e, int64_t f, int64_t g, int64_t h
) {
    return 2 * a + 3 * b - 5 * c + 7 * d - 11 * e + 13 * f - 17 * g + 19 * h;
}
