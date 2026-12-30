#include <psp2/kernel/cpu.h>
#include <stdio.h>
extern void runtime_console_line(const char *);
#include <psp2/audioout.h>
#include <psp2/kernel/threadmgr.h>
#include <stdint.h>
#include <stdatomic.h>

enum { FRAMES = 512 };
static int port = -1;
static SceUID worker = -1;
static atomic_int running,closing91;
void p2_audio_closing91(void){atomic_store(&closing91,1);}
int p2_audio_pending91(void){return worker>=0;}
static atomic_uint wake42, played48;
int p2_audio_ready48(void){
    if(worker<0)return -1;
    return atomic_load(&played48)==atomic_load(&wake42);
}
extern void audio_reopen42(void);
void p2_audio_resume42(void){
    // Leave all port operations to the worker, even after suspend.
    atomic_fetch_add(&wake42,1);
}
static int16_t pcm[2][2*FRAMES] __attribute__((aligned(64)));
static void *context;
static void (*render)(void *, int16_t *, unsigned);

static int open_audio41(void){
    return sceAudioOutOpenPort(SCE_AUDIO_OUT_PORT_TYPE_BGM,FRAMES,
                               SCE_AUDIO_OUT_SAMPLE_RATE_22050,SCE_AUDIO_OUT_MODE_STEREO);
}

static int output(SceSize size, void *arg) {
    (void)size;
    (void)arg;
    int id=sceKernelGetThreadId();
    int rc=sceKernelChangeThreadCpuAffinityMask(id,SCE_KERNEL_CPU_MASK_SYSTEM);
    int mask=sceKernelGetThreadCpuAffinityMask(id);
    char note[96];
    snprintf(note,sizeof note,"CORE512 audio mask=0x%x fourth=%d request=%d",mask,mask==SCE_KERNEL_CPU_MASK_SYSTEM,rc);
    runtime_console_line(note);
    unsigned page = 0, generation=0;
    while (atomic_load(&running)) {
        unsigned requested=atomic_load(&wake42);
        if (generation!=requested) {
            generation=requested;
            audio_reopen42();
            if(port>=0)sceAudioOutReleasePort(port);
            port=open_audio41();
            page=0;
        }
        if(port<0){
            sceKernelDelayThread(100000);
            if(atomic_load(&running))port=open_audio41();
            continue;
        }
        render(context, pcm[page], 2*FRAMES);
        if (sceAudioOutOutput(port, pcm[page]) < 0) {
            // The thread owns the port until p2_audio_stop joins it.
            sceAudioOutReleasePort(port);port=-1;
            while(atomic_load(&running)&&port<0){
                sceKernelDelayThread(100000);
                if(atomic_load(&running))port=open_audio41();
            }
            continue;
        }
        atomic_store(&played48,generation);
        page ^= 1;
    }
    if(port>=0&&!atomic_load(&closing91))sceAudioOutOutput(port, NULL);
    return 0;
}

int p2_audio_start(void *data, void (*mix)(void *, int16_t *, unsigned)) {
    if (worker >= 0) return -1;
    port = open_audio41();
    if (port < 0) return port;
    render = mix;
    context = data;
    atomic_store(&wake42, 0);
    atomic_store(&played48, 0);
    atomic_store(&running, 1);
    worker = sceKernelCreateThread("P2Audio", output, 0x10000100, 128*1024, 0, 0, NULL);
    if (worker >= 0 && sceKernelStartThread(worker, 0, NULL) >= 0) return 0;
    if (worker >= 0) sceKernelDeleteThread(worker);
    worker = -1;
    sceAudioOutReleasePort(port);
    return -2;
}

int p2_audio_stop(void) {
    atomic_store(&running, 0);
    unsigned timeout=1000000;
    /* Only bound the last join. Audio::drop owns and frees the Rust mixer
       exclusively on successful join. Session changes keep the normal drain. */
    if(worker<0)return -1;
    int rc=sceKernelWaitThreadEnd(worker,NULL,atomic_load(&closing91)?&timeout:NULL);
    if(rc<0){runtime_console_line("EXIT91 audio join failed, keeping mixer alive");return -1;}
    sceKernelDeleteThread(worker);
    worker = -1;
    if(port>=0)sceAudioOutReleasePort(port);
    port=-1;
    return 0;
}