static uint64_t began513;
/* Loading can run before the animated front end and after its release. */
#include "loading-4.16.h"
static int initial48;
static int bare_frames413;
static int loading_day219, card_shown219, loading33, progress33;
static int week_card600(void){
    return campaign27==3&&two_weeks600&&!second_week600?2:campaign27;
}
void scene_day219(int day){
    int week600=two_weeks600&&campaign27==3&&day>7;
    if(week600!=second_week600)card_shown219=0;
    second_week600=week600;
    if(week600)day-=7;
    if(loading_day219!=day){
        if(loading_day219>0&&day>0&&loading33)initial48=2;
        card_shown219=0;
    }
    loading_day219=day;
    // Legacy slots have no preview metadata. Once the VM restores the day
    // it also overrides a stale preview if recovery used the backup.
    if(loading33&&initial48==2&&day>0&&!card_shown219){
        release_day48();
        card_shown219=saved_card413(week_card600(),day);
        bare_frames413=card_shown219?3:0;
    }
}
static void begin_day34(int day){release_day48();card_shown219=0;scene_day219(day);}
static void line21(const char *msg,int err){
    if(!err && loading33)return;
    if(!err && loading_day219>0){
        if(card_shown219)return;
        if(loading219(week_card600(),loading_day219,NULL)){card_shown219=1;return;}
    }
    card_shown219=0;
    vita2d_wait_rendering_done();
    begin(NULL,960,544,0xff000000);
    if(logo21)vita2d_draw_texture_scale(logo21,272,81,.40625f,.40625f);
    else shell_title212(100,560,"POSTAL 2");
    shell_title212(230,730,err?L27("Ошибка загрузки","Loading error"):L27("Загрузка...","Loading..."));
    shell_hint212(296,870,msg);
    if(err){
        shell_hint212(375,870,log_path341());
        caption27(480,452,23,520,.5f,0xff4b4bff,L27("START    Выйти","START    Exit"),1);
    }else shell_hint212(464,815,L27("Первый запуск уровня может занять больше минуты.","The first level load can take more than a minute."));
    finish21(1);
}
/* Overlay the current view. present() owns begin and finish. */
static void tasks21(void){
    int shown=0;
    for(unsigned i=0;i<game.errand_count&&i<12;i++)if(game.errands[i].status)shown++;
    int step=shown>8?29:38,top=(544-120-(shown?shown:1)*step)/2;
    solid(0,0,960,544,0x80000000);
    shell_title212(top,670,day21(game.day));
    int row=0;
    for(unsigned i=0;i<game.errand_count&&i<12;i++){
        SceneErrand *e=&game.errands[i];
        if(!e->status)continue;
        int y=top+60+row*step;
        caption27(480,y,shown>8?20:24,670,.5f,e->status==2?0xffc0c0c0:0xff4b4bff,task21(e->title),1);
        if(e->status==2){
            const unsigned char *width=fancy27?widths27:advances;
            float span=0;
            for(const char *p=task21(e->title);*p;)span+=width[glyph(&p)];
            span=fminf(span*(shown>8?20.f:24.f)/23.f,670.f);
            vita2d_draw_line(476-span*.5f,y+19,484+span*.5f,y+10,0xff1010c0);
            vita2d_draw_line(476-span*.5f,y+20,484+span*.5f,y+11,0xff1010c0);
        }
        row++;
    }
    if(!shown)shell_hint212(top+60,670,L27("Нет активных поручений","No active errands"));
    shell_hint212(top+78+(shown?shown:1)*step,670,L27("SELECT    Карта города","SELECT    Map"));
}

/* Inter-level loading is synchronous: neither controller nor world ticks
   run between the first and final steps. The back buffer is the last
   game render, never a new call to the world renderer during transfer. */


static void progress_frame33(int value){
    if(!loading33 || value<=progress33 || value>100)return;
    if(value<100 && value-progress33<3 && value>1)return;
    vita2d_wait_rendering_done();
    begin(NULL,960,544,0xff000000);
    if(!p2_active75())return;
    progress33=value;
    if(day_card48){
        vita2d_draw_texture_scale(day_card48,117,0,726.f/512,544.f/512);
    }else if(initial48==1){
        if(logo21)vita2d_draw_texture_scale(logo21,272,81,.40625f,.40625f);
        shell_title212(230,730,L27("Загрузка...","Loading..."));
    }else if(!initial48&&last_rendered_mode>=0&&last_rendered_mode<4&&target[last_rendered_mode])
        vita2d_draw_texture_scale(target[last_rendered_mode],0,0,960.f/width22[last_rendered_mode],544.f/height22[last_rendered_mode]);
    // Entry.fuk, LevelLoadingView at 85 degrees. The 480x480 UV window
    // starts at y=-480. Only rows 398..408 of ProgressBar have alpha.
    const float left=339.1662f,top=461.5673f,width=282.09436f,height=6.14143f;
    float fill=fminf(width,width*(512.f/480.01218f)*value*.01f);
    if(strip34){
        vita2d_draw_texture_part_scale(strip34,left,top,8,0,480,11,width/480.f,height/11.f);
        // Clamp the leftmost source column, as in ProgressBarFinal's U panner.
        if(fill>0)vita2d_draw_texture_part_scale(strip34,left,top,0,0,1,11,fill,height/11.f);
    }else{
        solid(339,462,282,6,0xff000000);
        solid(339,463,(int)fill,4,0xff100cb4);
    }

    finish21(1);
}
void scene_progress33(int value){
    if(!loading33)return;
    if(value>0)progress_frame33(value);
    if(value<=0||value==100){
        release_day48();initial48=0;loading33=0;
        audio_pause(!sound_on);
        previous=started=sceKernelGetProcessTimeWide();frames=0;
    }
}
static void initial_progress48(int from_game){
    if(!began513)began513=sceKernelGetProcessTimeWide();
    initial48=from_game?2:1;
    initial_failed75=0;
    bare_frames413=(from_game&&day_card48)?3:0;
    loading33=1;progress33=0;
    progress_frame33(1);
    if(progress33==0){sceDisplayWaitVblankStart();progress_frame33(1);}
    initial_failed75=(progress33==0);
}
void scene_begin_travel33(const char *map){
    began513=sceKernelGetProcessTimeWide();
    loading33=1;progress33=0;
    (void)map;
    if(loading_day219>0&&!card_shown219){
        initial48=2;
        card_shown219=saved_card413(week_card600(),loading_day219);
    }
    audio_pause(1);
    progress_frame33(1);
    if(progress33==0){sceDisplayWaitVblankStart();progress_frame33(1);}
    initial_failed75=(progress33==0);
}


