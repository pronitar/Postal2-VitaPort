#ifndef POSTAL_CLOCKS_37_H
#define POSTAL_CLOCKS_37_H
#ifndef CLOCKS_MOCK37
#include <psp2/power.h>
#endif

/* Zero-initialize once. Use only on the game thread. attempted describes
 * startup, last_result is the last setter return code, actual is raw MHz. */
typedef struct Clock37 {
    int original, actual, owned, last_result, attempted;
} Clock37;

typedef struct ClockSet37 {
    Clock37 cpu, gpu, xbar;
    int bus, started;
} ClockSet37;

static inline void clock_read37(Clock37 *c, int target, int actual)
{
    c->actual = actual;
    /* A failed read cannot establish that another controller took over. */
    if (actual > 0 && actual != target) c->owned = 0;
}

static inline void clock_apply37(Clock37 *c, int target, int restore,
                                 int (*get)(void), int (*set)(int))
{
    clock_read37(c, target, get());
    if (restore) {
        if (!c->owned || c->actual != target) return;
        c->last_result = set(c->original);
    } else {
        c->original = c->actual;
        if (c->original <= 0 || c->original >= target) return;
        c->attempted = 1;
        c->last_result = set(target);
        c->owned = c->last_result == 0;
    }
    clock_read37(c, target, get());
}

static inline void clocks_poll37(ClockSet37 *s)
{
    clock_read37(&s->cpu, 444, scePowerGetArmClockFrequency());
    clock_read37(&s->gpu, 222, scePowerGetGpuClockFrequency());
    clock_read37(&s->xbar, 166, scePowerGetGpuXbarClockFrequency());
    s->bus = scePowerGetBusClockFrequency();
}

static inline void clocks_start37(ClockSet37 *s)
{
    if (s->started) return;
    s->started = 1;
    clock_apply37(&s->cpu, 444, 0, scePowerGetArmClockFrequency, scePowerSetArmClockFrequency);
    clock_apply37(&s->gpu, 222, 0, scePowerGetGpuClockFrequency, scePowerSetGpuClockFrequency);
    clock_apply37(&s->xbar, 166, 0, scePowerGetGpuXbarClockFrequency, scePowerSetGpuXbarClockFrequency);
    s->bus = scePowerGetBusClockFrequency();
}

static inline void clocks_stop37(ClockSet37 *s)
{
    if (!s->started) return;
    clock_apply37(&s->xbar, 166, 1, scePowerGetGpuXbarClockFrequency, scePowerSetGpuXbarClockFrequency);
    clock_apply37(&s->gpu, 222, 1, scePowerGetGpuClockFrequency, scePowerSetGpuClockFrequency);
    clock_apply37(&s->cpu, 444, 1, scePowerGetArmClockFrequency, scePowerSetArmClockFrequency);
    s->bus = scePowerGetBusClockFrequency();
}
#endif
