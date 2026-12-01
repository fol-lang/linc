#ifndef ARM_CERTIFIED_H
#define ARM_CERTIFIED_H

struct arm_split {
    unsigned a, b, c;
};

struct arm_small {
    unsigned char a, b, c;
};

struct arm_nested {
    unsigned char kind;
    unsigned long long stamp;
    struct arm_split sample;
};

typedef unsigned (*arm_callback)(void *context, unsigned value, unsigned long long stamp);

struct arm_split arm_sret(unsigned first, struct arm_split sample, unsigned long long tail);
unsigned long long arm_pair(unsigned first, unsigned long long pair, unsigned last);
struct arm_small arm_compact(struct arm_small sample);
float arm_float(float left, float right);
unsigned arm_invoke(arm_callback callback, void *context, unsigned value, unsigned long long stamp);
unsigned arm_layout(const struct arm_nested *value);

#endif
