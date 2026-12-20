#include <stdint.h>

static volatile int64_t state = 7;

int64_t syle_ext_bound(void) {
    return state;
}
