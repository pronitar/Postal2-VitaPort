static int core_try516(SceSize size,void *arg){
    (void)size;(void)arg;
    SceUID id=sceKernelGetThreadId();
    int rc=sceKernelChangeThreadCpuAffinityMask(id,SCE_KERNEL_CPU_MASK_SYSTEM);
    return rc==0&&sceKernelGetThreadCpuAffinityMask(id)==SCE_KERNEL_CPU_MASK_SYSTEM;
}
static int core516(void){
    int status=0;
    SceUID id=sceKernelCreateThread("P2CoreCheck",core_try516,0x10000110,32*1024,0,0,NULL);
    if(id<0)return -1;
    int rc=sceKernelStartThread(id,0,NULL);
    if(rc>=0)rc=sceKernelWaitThreadEnd(id,&status,NULL);
    sceKernelDeleteThread(id);
    return rc<0?-1:status;
}
/* Read-only version details from the main menu.
   The affinity probe is separate from finding a file on a writable volume. */
#include <psp2/io/stat.h>
extern int xpatch79e(void);
static uint64_t prompt_wait71b;
static uint64_t active_time71b(uint64_t elapsed){
    return elapsed>=prompt_wait71b?elapsed-prompt_wait71b:elapsed;
}
typedef struct { int version,xp,core,cap_file,aw,pl; } Status79e;
static Status79e status79e(void){
    const char *files[]={"ur0:tai/CapUnlocker.skprx","ux0:tai/CapUnlocker.skprx"};
    Status79e d={boot_version51(),xpatch79e(),core516(),0,addon79e(1),addon79e(3)};
    for(unsigned i=0;i<sizeof files/sizeof *files;i++){
        SceIoStat st={0};
        if(sceIoGetstat(files[i],&st)>=0&&SCE_S_ISREG(st.st_mode)&&st.st_size>0){d.cap_file=1;break;}
    }
    char msg[120];
    snprintf(msg,sizeof msg,"CHECK79E game=%d xp=%d fourth=%d cap_file=%d aw=%d pl=%d",d.version,d.xp,d.core,d.cap_file,d.aw,d.pl);
    runtime_console_line(msg);
    return d;
}
static int problems85(int version,int xp,int aw,int pl){
    return version!=5100||xp!=1||(aw&&aw!=version)||(pl&&pl!=version);
}
static void status_draw79e(Status79e d){
    const unsigned paper=0xffe6f3ff, ink=0xffa6bbce, alert=0xff799bff;
    begin(NULL,960,544,0xff141018);
    front_back25();
    solid(0,0,960,544,0xb0000000);
    vita2d_texture *brand=fe22.pic[2]?fe22.pic[2]:logo21;
    if(brand){
        float w=vita2d_texture_get_width(brand),h=vita2d_texture_get_height(brand);
        float zoom=fminf(305.f/w,135.f/h);
        vita2d_draw_texture_scale(brand,211.f-.5f*w*zoom,138.f-.5f*h*zoom,zoom,zoom);
    }else panel_text79f(211,106,46,325,.5f,MENU_FOCUS47,"POSTAL 2",1);
    panel_text79f(211,219,21,354,.5f,ink,"Postal 2 - Vita Port",0);
    panel_text79f(211,247,28,326,.5f,paper,"v0.1.3 public beta",1);
    panel_text79f(211,308,18,368,.5f,ink,PORT91("Рекомендуемая версия","Recommended version"),0);
    panel_text79f(211,334,23,368,.5f,paper,"Steam / GOG   v5100",0);
    panel_text79f(211,363,20,368,.5f,paper,PORT91("Английская версия с xPatch","English with xPatch installed"),0);
    panel_text79f(211,400,19,368,.5f,paper,PORT91("Русификатор от Fulmen","Russian translation by Fulmen"),0);
    panel_text79f(211,424,17,368,.5f,ink,PORT91("По желанию","Optional"),0);
    panel_text79f(438,41,37,478,0,MENU_FOCUS47,PORT91("Проверка версии","Version check"),1);
    char game[68];
    snprintf(game,sizeof game,"POSTAL 2   v%d",d.version);
    panel_text79f(440,101,17,470,0,ink,PORT91("Установленная игра","Installed game"),0);
    panel_text79f(440,123,24,470,0,d.version==5100?paper:alert,game,0);
    if(d.version!=5100)panel_text79f(440,154,17,480,0,alert,PORT91("Возможны ошибки загрузки и сохранения","Loading and saving may be unreliable"),0);

    panel_text79f(440,186,17,470,0,ink,PORT91("Дополнения","Expansions"),0);
    for(int i=0;i<2;i++){
        const int version=i?d.pl:d.aw, y=210+i*31;
        const int ready=version>0 && version==d.version;
        char mismatch[60];
        const char *value;
        if(ready)value=PORT91("Установлено","Installed");
        else if(version<0)value=PORT91("Проверьте файлы","Check files");
        else if(!version)value=PORT91("Не установлено","Not installed");
        else{
            snprintf(mismatch,sizeof mismatch,PORT91("v%d несовместима","v%d incompatible"),version);
            value=mismatch;
        }
        panel_text79f(440,y,20,244,0,paper,i?"Paradise Lost":"Apocalypse Weekend",0);
        panel_text79f(906,y,19,216,1,ready?paper:version?alert:ink,value,0);
    }
    panel_text79f(440,292,17,470,0,ink,"xPatch",0);
    const char *xp=d.xp==1?PORT91("Установлен","Installed"):d.xp==0?PORT91("Не обнаружен","Not detected"):PORT91("Версия не подтверждена","Unverified build");
    panel_text79f(440,313,22,470,0,d.xp==1?paper:alert,xp,0);

    panel_text79f(440,363,17,470,0,ink,"CapUnlocker",0);
    const char *core=d.core==1?(d.cap_file?PORT91("Установлен","Installed"):PORT91("Четвёртое ядро доступно","Fourth core available")):
        d.cap_file?PORT91("Установлен, ядро недоступно","Installed, core unavailable"):
        d.core<0?PORT91("Не удалось проверить","Check failed"):PORT91("Не обнаружен","Not detected");
    panel_text79f(440,384,22,482,0,d.core==1?paper:alert,core,0);
    const char *hint=d.core==1?(d.cap_file?PORT91("Четвёртое ядро доступно","Fourth core available"):NULL):
        d.cap_file?PORT91("Проверьте, включён ли плагин","Check that the plugin is enabled"):
        d.core<0?NULL:PORT91("Рекомендуется установить для корректной работы","For best results, install CapUnlocker");
    if(hint)panel_text79f(440,415,17,487,0,ink,hint,0);
    panel_text79f(480,477,26,820,.5f,MENU_FOCUS47,PORT91("Назад","Back"),1);
    finish21(1);
}
static void status_window79e(void){
    unsigned last=~0u;
    int armed=0;
    status_draw79e(status79e());
    for(;;){
        sceDisplayWaitVblankStart();
        SceCtrlData p={0};
        if(sceCtrlPeekBufferPositive(0,&p,1)>0){
            unsigned hit=p.buttons&~last;last=p.buttons;
            int x=0,y=0,c=menu_contact29(&x,&y),tap=c==1&&armed;armed=c==0;
            if((hit&(SCE_CTRL_START|SCE_CTRL_CROSS|SCE_CTRL_CIRCLE|SCE_CTRL_SELECT))||(tap&&y>=476))break;
        }
    }
    pad28_reset();
}
static int startup516(void){
    prompt_wait71b=0;
    int lang=text_language85();
    if(lang)english27=lang==2;
    load_logo51();
    init_pause79f();
    init_checks91();
    front22(1,0);
    return 1;
}
