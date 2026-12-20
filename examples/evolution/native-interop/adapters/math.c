#include "math.h"

SyleInt syle_ext_square(SyleInt value) {
    const SyleInt limit = 3037000499LL;
    if (value < -limit || value > limit) return -1;
    return value * value;
}

SyleInt syle_ext_score(SyleInt first, SyleInt second, SyleInt third,
                      SyleInt fourth, SyleInt fifth, SyleInt sixth) {
    typedef unsigned __int64 Bits;
    Bits sum = (Bits)first + 3 * (Bits)second + 7 * (Bits)third +
               17 * (Bits)fourth + 31 * (Bits)fifth + 65 * (Bits)sixth;
    /* Keep signed interpretation explicit for high-bit results. */
    if (sum <= 0x7fffffffffffffffULL) return (SyleInt)sum;
    return -1LL - (SyleInt)~sum;
}
