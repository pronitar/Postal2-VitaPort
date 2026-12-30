/* Local profile browser. Its campaign cursor never changes the active game. */
#ifdef AWARDS_UI_TEST211
#include "awards-ui-test-2.11/fixture.h"
#else
#include "awards-data-0.1.3.h"
#endif
enum { AWARD_COLS212=4, AWARD_ROWS212=3 };
typedef struct { int campaign,count,earned,row,details; } AwardNav211;
static void awards_select211(AwardNav211 *n,int campaign){
    if(!boot_available51(campaign))campaign=0;
    *n=(AwardNav211){.campaign=campaign,.count=awards_count211(campaign)};
    for(int i=0;i<n->count;i++){
        Award211 a={0};
        if(awards_get211(campaign,i,english27,&a)!=1){n->count=-1;break;}
        n->earned+=!!a.unlocked;
    }
}
static void awards_input211(AwardNav211 *n,unsigned buttons){
    if(buttons&SCE_CTRL_CIRCLE){n->details=0;return;}
    if(buttons&(SCE_CTRL_LTRIGGER|SCE_CTRL_RTRIGGER)){
        int d=(buttons&SCE_CTRL_LTRIGGER)?-1:1;
        int next=step_campaign51(n->campaign,d,4);if(next!=n->campaign)awards_select211(n,next);return;
    }
    if(n->count<=0)return;
    const int stride=AWARD_COLS212;
    if(buttons&SCE_CTRL_CROSS)n->details^=1;
    else if(buttons&SCE_CTRL_LEFT)n->row=(n->row+n->count-1)%n->count;
    else if(buttons&SCE_CTRL_RIGHT)n->row=(n->row+1)%n->count;
    else if(buttons&SCE_CTRL_UP){
        if(n->row>=stride)n->row-=stride;
        else n->row+=((n->count-1-n->row)/stride)*stride;
    }else if(buttons&SCE_CTRL_DOWN){
        n->row=n->row+stride<n->count?n->row+stride:n->row%stride;
    }
}
/* Keep the only hidden-data gate shared by rows, details and notifications. */
static void awards_mask211(Award211 *a){
    a->title[sizeof a->title-1]=a->description[sizeof a->description-1]=a->key[sizeof a->key-1]=0;
    if(a->hidden&&!a->unlocked){
        strcpy(a->title,L27("Скрытое достижение","Hidden achievement"));
        strcpy(a->description,L27("Описание откроется после получения.","The description will appear when you unlock it."));
        a->key[0]=0;a->current=a->target=0;
    }
    if(!a->title[0])strcpy(a->title,L27("Достижение","Achievement"));
}
static const char *awards_status211(const Award211 *a,char *buf,size_t len){
    if(a->unlocked)return L27("Получено","Unlocked");
    if(a->target<=0)return L27("Закрыто","Locked");
    snprintf(buf,len,"%d / %d",a->current,a->target);return buf;
}
static void awards_emblem211(const Award211 *a,int x,int y,int side,int menu){
    if(a->key[0]&&awards_icon211(a->key,x,y,side))return;
    /* No invented artwork for concealed achievements or an absent local atlas. */
    solid(x,y,side,side,0xff555555);
    const char *label=a->hidden&&!a->unlocked?"?":a->unlocked?"+":"-";
    if(menu)menu_text418(x+side/2,y+side/7,side*.54f,side,.5f,a->unlocked?MENU_TEXT_SELECTED:MENU_TEXT_INFO,label);
    else caption27(x+side/2,y+side/7,side*.54f,side,.5f,a->unlocked?focus28:0xffffffff,label,1);
}
/* Measure the real UI glyph advances. Never cut between bytes of a glyph. */
static void awards_lines211(int x,int y,int width,int size,int limit,const char *s,int center,int menu){
    const unsigned char *widths=menu?menu_widths418(MENU_TEXT_INFO):fancy27?widths27:advances;
    for(int i=0;i<limit&&*s;i++){
        while(*s==' '||*s=='\r'||*s=='\n')s++;
        const char *p=s,*space=NULL;
        int span=0,chars=0;
        while(*p&&*p!='\n'&&*p!='\r'&&chars<106){
            const char *next=p;unsigned g=glyph(&next);
            if((span+widths[g])*size>width*23)break;
            if(*p==' ')space=p;
            span+=widths[g];p=next;chars++;
        }
        if(p==s)break;
        if(*p&&*p!=' '&&*p!='\n'&&*p!='\r'&&space)p=space;
        char line[224];size_t len=p-s;
        memcpy(line,s,len);line[len]=0;
        s=p;while(*s==' '||*s=='\r'||*s=='\n')s++;
        if(*s&&i==limit-1)strcat(line,"...");
        if(menu)menu_text418(x,y+i*(size+5),size,width,center?.5f:0,MENU_TEXT_INFO,line);
        else caption27(x,y+i*(size+5),size,width,center?.5f:0,0xffffffff,line,1);
    }
}
/* MenuAchievementList uses four icons per row with contextual help.
   On Vita the D-pad replaces hovering, and scrolls the focused row into view. */
static void awards_paint211(const AwardNav211 *n,int live){
    menu_begin47(live,1,-1,8,655,L27("Достижения","Achievements"));
    char text[160],status[48];
    if(n->count<=0){
        menu_text418(480,62,20,670,.5f,MENU_TEXT_SELECTED,campaign28(n->campaign));
        menu_notice47(251,790,n->count<0?L27("Не удалось загрузить достижения","Could not load achievements"):
            L27("Не удалось прочитать достижения из файлов игры.","Could not load achievements from the game files."),n->count<0);
        menu_hint47(493,780,L27("L / R   Кампания        O   Назад","L / R   Campaign        O   Back"));
        finish21(1);return;
    }
    snprintf(text,sizeof text,step_campaign51(n->campaign,1,4)==n->campaign?"%s      %d / %d":"L   <   %s   >   R      %d / %d",campaign28(n->campaign),n->earned,n->count);
    menu_text418(480,57,20,640,.5f,MENU_TEXT_INFO,text);
    int end=(n->count+AWARD_COLS212-1)/AWARD_COLS212-AWARD_ROWS212;
    int start=n->row/AWARD_COLS212-1;
    if(start>end)start=end;
    if(start<0)start=0;
    int first=start*AWARD_COLS212;
    Award211 chosen={0};
    for(int k=0;k<AWARD_ROWS212*AWARD_COLS212&&first+k<n->count;k++){
        int idx=first+k,selected=idx==n->row;
        if(n->details&&!selected)continue;
        Award211 a={0};
        if(awards_get211(n->campaign,idx,english27,&a)!=1)continue;
        awards_mask211(&a);
        if(selected)chosen=a;
        if(n->details)break;
        int x=294+k%AWARD_COLS212*95,y=96+k/AWARD_COLS212*95;
        if(selected){
            /* The stroke is outside the visible icon. No tint on the local art. */
            solid(x-4,y-4,95,95,0xff000000);
            solid(x-3,y-3,93,93,0xffffffff);
            solid(x-2,y-2,91,91,focus28);
            solid(x-1,y-1,89,89,0xff000000);
        }
        awards_emblem211(&a,x,y,87,1);
    }
    if(n->details)awards_emblem211(&chosen,416,107,128,1);
    int y=n->details?251:378;
    const char *state=awards_status211(&chosen,status,sizeof status);
    menu_text418(480,y,23,793,.5f,MENU_TEXT_SELECTED,chosen.title);
    menu_text418(480,y+30,16,430,.5f,MENU_TEXT_META,state);
    awards_lines211(480,y+52,813,17,n->details?8:2,chosen.description,1,1);
    if(!n->details){
        if(start>0)menu_text418(270,103,23,47,.5f,MENU_TEXT_CONTROL,"^");
        if(start<end)menu_text418(270,333,23,47,.5f,MENU_TEXT_CONTROL,"v");
    }
    menu_text418(480,494,21,764,.5f,MENU_TEXT_INFO,n->details?L27("O   К списку","O   List"):
        L27("X   Подробнее      Квадрат   Сбросить всё      O   Назад","X   Details      Square   Reset all      O   Back"));
    finish21(1);
}
static void awards_toast211(void){
    /* AchievementHUD timing and placement, scaled to the native Vita viewport. */
    static uint64_t since;
    static int visible;
    static Award211 a;
    uint64_t now=sceKernelGetProcessTimeWide();
    if(!visible||now-since>=5500000){
        visible=awards_pop211(english27,&a)==1;
        if(!visible)return;
        awards_mask211(&a);
        since=now;
    }
    uint64_t age=now-since;
    float slide=age<250000?age/250000.f:age>5250000?(5500000-age)/250000.f:1.f;
    int top=rows85(94)+5, dx=(int)((slide-1.f)*830.f);
    awards_emblem211(&a,19+dx,top,82,0);
    char msg[100];
    if(a.unlocked)strcpy(msg,L27("Достижение получено!","Achievement Unlocked!"));
    else if(a.target>0)snprintf(msg,sizeof msg,L27("Прогресс   %d / %d","Progress   %d / %d"),a.current,a.target);
    else strcpy(msg,L27("Прогресс достижения","Achievement progress"));
    caption27(120+dx,top-3,21,700,0,focus28,msg,1);
    caption27(120+dx,top+22,18,700,0,0xffffffff,a.title,1);
    awards_lines211(120+dx,top+44,700,15,2,a.description,0,0);
}