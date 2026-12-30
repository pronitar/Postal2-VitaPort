/* One entry per campaign, even when the data root is missing. */
static void mode_label71b(int y,int selected,const char *label){
    shell_row212(187,y,25,340,selected,label);
}
static void mode_row53(int i,int y,int selected,int missing){
    const int v=missing?0:installed52(i),ok=!missing&&boot_available51(i);
    const char *label=i==1?"Apocalypse Weekend":campaign28(i);
    const char *status=v?L27("Несовместимая версия","Incompatible version"):L27("Не установлено","Not installed");
    const char *info=(!ok&&i==2)?L27("Требуется Apocalypse Weekend","Requires Apocalypse Weekend"):NULL;
    if(ok)mode_label71b(y,selected,label);
    else caption27(187,y,23,340,0,0xff555555u,label,1);
    if(!ok)menu_text418(773,y+(info?-5:4),20,232,1,MENU_TEXT_INFO,status);
    if(info)menu_text418(773,y+16,16,232,1,MENU_TEXT_META,info);
}
static int fresh_button53(int *released,uint32_t buttons,uint32_t key){
    if(!(buttons&key))*released=1;
    return *released&&(buttons&key);
}
static void missing_modes53(void){
    begin(NULL,960,544,0xff000000);
    const int profile=boot_available51(0);
    const char *why=boot_error51();
    if(profile){
        shell_title212(32,860,L27("Ошибка профиля","Profile error"));
        const int file=why&&strstr(why,"Not a profile folder");
        menu_text418(480,93,22,890,.5f,MENU_TEXT_INFO,file?
            L27("Вместо папки game найден файл. Проверьте путь ниже.","A file is blocking the game folder. Check the path below."):
            L27("Не удалось создать папку game. Проверьте свободное место и доступ к записи.","Could not create the game folder. Check free space and write access."));
        const char *path=why?strstr(why,": "):NULL;
        if(path)why=path+2;
    }else{
        shell_title212(32,860,L27("Игра не найдена или повреждена","Game missing or damaged"));
        menu_text418(480,93,22,890,.5f,MENU_TEXT_INFO,L27("Нужна версия 5100 в ux0:data/POSTAL2Complete/","Use version 5100 in ux0:data/POSTAL2Complete/"));
    }
    for(int i=0;i<4;i++)mode_row53(i,154+i*47,0,!profile);
    if(why&&*why)menu_text418(480,350,19,900,.5f,MENU_TEXT_META,why);
    shell_title212(410,850,L27("START  -  Выход","START  -  Exit"));
    front_footer418(1,-1);
    finish21(1);
    int released=0;
    for(;;){
        SceCtrlData pad={0};
        sceDisplayWaitVblankStart();
        if(sceCtrlPeekBufferPositive(0,&pad,1)>0&&fresh_button53(&released,pad.buttons,SCE_CTRL_START))return;
    }
}

