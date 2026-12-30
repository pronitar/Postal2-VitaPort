/* Shell menus use the same typefaces and selection colours as New Game.
   Permanent access is read from the profile. Test switches live only in RAM. */
static int access212,enhanced212,mode_flags212,mode_cmd212;
static int owner212=-1;
static int cheat_page212;
static int cheats_open212(void){return (access212&1)||(mode_flags212&1);}
static int enhanced_row212(void){return (access212&2)?(campaign27==3?1:2):-1;}
static int can_start212(int c){
    if(owner212>=0&&owner212!=c){
        why27=L27("Для смены кампании перезапустите игру.","Restart the application to change campaigns.");return 0;
    }
    return ready28(c);
}
void scene_modes212(int access,int flags){
    if(access>=0)access212=access;
    mode_flags212=flags;
}
void scene_mode_result212(int ok){
    scene_notice(ok?L27("Читы включены. Достижения отключены.","Cheats on. Achievements disabled."):
                    L27("Не удалось выполнить команду.","The command could not be run."));
}
#ifndef P2_UI_ONLY212
extern int modes_label212(int,int,char*,char*);
#endif
static int cheat_count212(void){return cheat_page212==0?20:cheat_page212==1?18:14-(campaign27!=3);}
static int cheat_id212(int sel){
    int id=(cheat_page212+1)*100+1+sel;
    if(id>=302&&campaign27!=3)++id;
    return id;
}
static void mode_paint212(int scr,int sel,int live){
    int extra=scr==EXTRA_WARN212;
    const char *title=extra?L27("Расширенная игра","Enhanced Mode"):L27("Читы","Cheats");
    if(scr==CHEATS212){
        char heading[120],selected[256]={0};
        snprintf(heading,sizeof heading,"%s   %d / 3",title,cheat_page212+1);
        menu_begin47(live,2,-1,35,640,heading);
        int n=cheat_count212(),top=(sel/10)*10;
        for(int i=top;i<n&&i<top+10;i++){
            char name[64]={0},help[256]={0};
            int id=cheat_id212(i);
            if(!modes_label212(id,english27,name,help))snprintf(name,sizeof name,"%s %d",L27("Код","Code"),id);
            if(i==sel)snprintf(selected,sizeof selected,"%s",help);
            shell_row212(265,99+(i-top)*32,23,460,i==sel,name);
        }
        menu_hint47(438,842,selected);
        char hint[200];snprintf(hint,sizeof hint,"%d / %d     %s",sel+1,n,
            L27("L / R - ещё читы     X - применить     O - назад","L / R - more cheats     X - apply     O - back"));
        menu_hint47(488,790,hint);
    }else{
        menu_begin47(live,2,-1,100,820,title);
        menu_hint47(191,850,extra?L27("В расширенной игре нельзя получать достижения.","Achievements are disabled in Enhanced Mode."):
          L27("Читы отключат достижения для этой игры и её сохранений.","Using cheats disables achievements for this game and its saves."));
        menu_hint47(232,820,extra?L27("Включить расширенную игру?","Enable Enhanced Mode?"):
            L27("Предупреждение появится только один раз. Включить читы?","This is your only warning. Enable cheats?"));
        menu_row47(325,307,355,!sel,L27("Нет","No"),NULL);
        menu_row47(325,354,355,sel,L27("Да","Yes"),NULL);
    }
    finish21(1);
}
