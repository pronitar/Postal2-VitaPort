#ifndef P2_PAD_29
#define P2_PAD_29
#include <psp2/touch.h>
#include <stdint.h>
#include <string.h>

/* A contact keeps its initial zone until release. */
enum { PAD28_PREV=1, PAD28_NEXT=2, PAD47_ZIPPER=8,
       PAD29_CAPTURED=32,PAD41_ITEM=64,PAD41_HIDE=128 };
static struct {
    SceTouchPanelInfo area;
    int touch,wait_clear;
    unsigned previous;
    uint16_t zone[256];
} pad28;

static int enabled65;
static int touch65(const SceTouchData *);
static void close65(void);
static void pad28_reset(void){
    close65();
    pad28.previous=0;
    pad28.wait_clear=1;
    memset(pad28.zone,0,sizeof pad28.zone);
}
static void pad28_init(void){
    pad28_reset();
    pad28.touch=sceTouchSetSamplingState(SCE_TOUCH_PORT_FRONT,SCE_TOUCH_SAMPLING_STATE_START)>=0;
    if(pad28.touch && (sceTouchGetPanelInfo(SCE_TOUCH_PORT_FRONT,&pad28.area)<0||
       pad28.area.maxDispX<=pad28.area.minDispX||pad28.area.maxDispY<=pad28.area.minDispY)){
        pad28.area=(SceTouchPanelInfo){.maxDispX=1919,.maxDispY=1087};
    }
}
static unsigned pad28_corner(int x,int y){
    const SceTouchPanelInfo *a=&pad28.area;
    int w=a->maxDispX-a->minDispX+1,h=a->maxDispY-a->minDispY+1;
    x-=a->minDispX;y-=a->minDispY;
    if(x<0||y<0||x>=w||y>=h)return 0;
    if(x*960/w<108 && y*544/h>=444)return 512u;
    if(x*960/w>=842&&y*544/h>=24&&y*544/h<195)
        return y*544/h<113?PAD41_HIDE:PAD41_ITEM;
    if(y*100<h*35)return x*4<w?PAD28_PREV:x*4>=3*w?PAD28_NEXT:0;
    if(y*100>=h*65)return x*4>=3*w?PAD47_ZIPPER:0;
    return 0;
}
static unsigned pad28_touch93(int selector){
    if(!pad28.touch)return 0;
    SceTouchData data={0};
    int n=sceTouchPeek(SCE_TOUCH_PORT_FRONT,&data,1);
    if(n<=0||data.reportNum>SCE_TOUCH_MAX_REPORT){
        pad28.wait_clear=1;
        return 0;
    }
    if(!data.reportNum)pad28.wait_clear=0;
    if(pad28.wait_clear)return 0;
    if(selector && touch65(&data))return 256;
    unsigned result=0;
    uint16_t next[256]={0};
    for(unsigned i=0;i<data.reportNum;i++){
        const SceTouchReport *r=&data.report[i];
        unsigned z=pad28.zone[r->id];
        if(!z)z=PAD29_CAPTURED|pad28_corner(r->x,r->y);
        next[r->id]=(uint16_t)z;
        result|=z&~PAD29_CAPTURED;
    }
    memcpy(pad28.zone,next,sizeof next);
    return result;
}
static int pad34_map_selected(void);
static void open_map41(void);
static unsigned pad28_input(const SceCtrlData *p,unsigned pressed,uint64_t now,
                            int toggle,int *crouched,int *panel,int touching_use){
    unsigned b=p->buttons;
    unsigned actions=(p->ly<90?2u:0)|(p->ly>166?4u:0)|(p->lx<90?8u:0)|(p->lx>166?16u:0)|
        (b&SCE_CTRL_CROSS?32u:0)|(b&SCE_CTRL_RTRIGGER?128u:0)|
        (b&SCE_CTRL_LTRIGGER?131072u:0)|(pressed&SCE_CTRL_SQUARE?256u:0);
    (void)now;
    unsigned zones=pad28_touch93(1);
    if(zones&256u)zones=0;
    unsigned edge=zones&~pad28.previous;
    pad28.previous=zones;
    if((zones&3u)!=3u){
        if(edge&PAD28_PREV)actions|=1048576u;
        if(edge&PAD28_NEXT)actions|=4096u;
    }
    if((edge&512u)&&!*panel)actions|=4194304u;
    if(edge&PAD47_ZIPPER)actions|=2048u;
    if(edge&PAD41_HIDE)actions|=1u<<21;
    if((pressed&SCE_CTRL_TRIANGLE)||(edge&PAD41_ITEM)){
        if(!touching_use&&pad34_map_selected())open_map41();else actions|=32768u;
    }
    if(toggle){
        if(pressed&SCE_CTRL_CIRCLE)*crouched=!*crouched;
    }else *crouched=0;
    if(toggle?*crouched:!!(b&SCE_CTRL_CIRCLE))actions|=512u;
    if(pressed&SCE_CTRL_UP)actions|=524288u;
    if(pressed&SCE_CTRL_LEFT)actions|=8192u;
    if(pressed&SCE_CTRL_RIGHT)actions|=16384u;
    if(pressed&SCE_CTRL_DOWN)actions|=65536u;
    *panel=0;
    return actions;
}
// In modal screens all game zones are inactive. Consume a whole gesture once.
static int menu_contact29(int *x,int *y){
    if(!pad28.touch)return 0;
    SceTouchData data={0};
    if(sceTouchPeek(SCE_TOUCH_PORT_FRONT,&data,1)<=0)return -1;
    if(data.reportNum!=1)
        return data.reportNum==0?0:-1;
    const SceTouchPanelInfo *a=&pad28.area;
    const SceTouchReport *p=data.report;
    *x=((int)p->x-a->minDispX)*960/(a->maxDispX-a->minDispX+1);
    *y=((int)p->y-a->minDispY)*544/(a->maxDispY-a->minDispY+1);
    return 1;
}
#endif

