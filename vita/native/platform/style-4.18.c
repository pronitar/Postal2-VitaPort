/* ShellMenuCW layout at 960 x 544. Frontend resources are released on game start.
   In play, only use the last game frame and the resident menu typeface. */
static void shell_back212(int live,int wide){
    begin(NULL,960,544,0xff000000);
    if(live){
        int q=last_rendered_mode;
        if(target[q])vita2d_draw_texture_scale(target[q],0,0,960.f/width22[q],544.f/height22[q]);
        solid(0,0,960,544,0x80000000);
    }else if(fe22.state>0){
        wide_glow28=wide;
        front_back25();
        wide_glow28=0;
    }
}
/* Standard menu contract: pass content and focus only. A specialised screen
   can reuse shell_row212 for a denser list, while retaining the same palette. */
enum { MENU_TITLE47=36,MENU_LABEL47=26,MENU_VALUE47=23,MENU_HINT47=18 };
static uint32_t menu_tone47(int selected){return selected?MENU_FOCUS47:MENU_IDLE47;}
static void shell_title212(int y,int width,const char *label){
    menu_text418(480,y,MENU_TITLE47,width,.5f,MENU_TEXT_SELECTED,label);
}
static void shell_row212(int x,int y,int size,int width,int selected,const char *label){
    menu_text418(x,y,size,width,0,selected?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,label);
}
static void menu_notice47(int y,int width,const char *text,int error){
    if(!text||!*text)return;
    if(error)solid(0,y-4,960,32,0xad000000u);
    menu_text418(480,y,MENU_HINT47,width,.5f,error?MENU_TEXT_ERROR:MENU_TEXT_INFO,text);
}
static void menu_hint47(int y,int width,const char *text){menu_notice47(y,width,text,0);}
static void shell_hint212(int y,int width,const char *text){menu_hint47(y,width,text);}
static void menu_begin47(int live,int wide,int x,int y,int width,const char *title){
    shell_back212(live,wide);
    if(!title)return;
    if(x<0)shell_title212(y,width,title);
    else shell_row212(x,y,MENU_TITLE47,width,1,title);
}
static void menu_row47(int x,int y,int width,int selected,const char *label,const char *value){
    int split=value&&*value?width*3/5:width;
    shell_row212(x,y,MENU_LABEL47,split,selected,label);
    if(split<width)menu_text418(x+width,y+2,MENU_VALUE47,width-split-12,1,selected?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,value);
}