#include "arm-certified.h"

struct arm_split arm_sret(unsigned first, struct arm_split sample, unsigned long long tail) {
    return (struct arm_split){sample.a + first, sample.b + (unsigned)tail,
                              sample.c + (unsigned)(tail >> 32)};
}

unsigned long long arm_pair(unsigned first, unsigned long long pair, unsigned last) {
    return pair + first + ((unsigned long long)last << 32);
}

struct arm_small arm_compact(struct arm_small sample) {
    return (struct arm_small){sample.c, sample.a, sample.b};
}

float arm_float(float left, float right) {
    return left + right * 2.0f;
}

unsigned arm_invoke(arm_callback callback, void *context, unsigned value, unsigned long long stamp) {
    return callback(context, value, stamp);
}

unsigned arm_layout(const struct arm_nested *value) {
    return value->kind + (unsigned)value->stamp + value->sample.c;
}
