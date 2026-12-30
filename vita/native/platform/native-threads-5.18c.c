/* VitaSDK's cancellable wait expects the event flag of a pthread. Our
 * sceKernelCreateThread workers are native kernel threads, and don't have
 * a pthread cancellation event. Use the SDK's normal semaphore wait there,
 * retaining the timeout, kernel scheduling and all pthread semantics. */
#include <psp2/types.h>
#include <vitasdk/utils.h>
#include <string.h>
extern int pte_osSemaphorePend(SceUID sem, unsigned *timeout_ms);
extern int __real_pte_osSemaphoreCancellablePend(SceUID sem, unsigned *timeout_ms);
int __wrap_pte_osSemaphoreCancellablePend(SceUID sem, unsigned *timeout_ms) {
    void *slot = vitasdk_get_pthread_data(0);
    void *thread = NULL;
    if (slot) memcpy(&thread,slot,sizeof(thread));
    if (!thread) return pte_osSemaphorePend(sem,timeout_ms);
    return __real_pte_osSemaphoreCancellablePend(sem,timeout_ms);
}
