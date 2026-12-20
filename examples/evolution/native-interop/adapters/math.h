/* Matching declarations for Windows x64 C ABI version 1. */
typedef signed __int64 SyleInt;
typedef char SyleIntMustBeEightBytes[sizeof(SyleInt) == 8 ? 1 : -1];

SyleInt syle_ext_square(SyleInt value);
SyleInt syle_ext_score(SyleInt first, SyleInt second, SyleInt third,
                      SyleInt fourth, SyleInt fifth, SyleInt sixth);
