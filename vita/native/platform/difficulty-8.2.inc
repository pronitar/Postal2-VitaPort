/* ShellMenuCW + MenuTheyHateMe. These pages use the normal shell background. */
static struct {
    int level,rows,pitch,span;
    float size;
    const unsigned char *width;
    char line[32][112*4+1];
} layout79h;
static int data79h=-1;
static int list86=-1,holiday86;
static int levels86(void){return campaign27==3?15:16;}
static void set_level86(int value){
    if(value==level27)return;
    level27=value;
    if(level27>=13)enhanced212=0;
    dirty_cfg27=1;
}
static void load_difficulty79h(int campaign){
    list86=-1;day_choice86=0;holiday86=campaign!=3&&season_row79();
    int pl=campaign==3;
    if(data79h!=pl){
        memset(&diff79h,0,sizeof diff79h);
        Stream53c *f=ui500_open(root500(),22,campaign);
        if(f){
            if(ui500_read(&diff79h,1,sizeof diff79h,f)==sizeof diff79h)data79h=pl;
            else {data79h=-1;memset(&diff79h,0,sizeof diff79h);}
            ui500_close(f);
        }else data79h=-1;
        layout79h.level=-1;
    }
    accepted28=level27;
}
static int explain79h(void){
    if(accepted28==level27)return 0;
    accepted28=level27;
    return level27>=12&&level27<=15;
}
static int wrap79h(const char *text,int width,float size){
    const unsigned char *adv=layout79h.width;
    const char *p=text;
    int rows=0;
    while(*p){
        while(*p==' ')++p;
        if(!*p)break;
        if(rows>=32)return 33;
        const char *a=p,*space=NULL;
        int span=0,count=0;
        while(*p&&*p!='\n'){
            if(*p==' ')space=p;
            const char *next=p;
            int w=adv[glyph(&next)];
            if(count>=112||(count>0&&(span+w)*size>23.f*width)){
                if(space&&space>a)p=space;
                break;
            }
            p=next;span+=w;count++;
        }
        size_t n=p-a;
        memcpy(layout79h.line[rows],a,n);
        layout79h.line[rows++][n]=0;
        if(*p=='\n')p++;
    }
    return rows;
}
static int difficulty_menu79h(int sel,int paint){
    if(!paint)return 2;
    const Note79h *d=&diff79h.note[(unsigned)(level27-12)<4?level27-12:0];
    const char *title=d->title[0]?d->title:difficulty28();
    const char *ok=d->ok[0]?d->ok:L27("Я справлюсь!","I can take it!");
    const char *back=d->cancel[0]?d->cancel:L27("Мне страшно!","I'm scared!");
    const char *body=d->body[0]?d->body:L27("Не удалось прочитать описание сложности.","Difficulty description unavailable.");
    shell_back212(0,2);
    const unsigned char *adv=menu_widths418(MENU_TEXT_INFO);
    if(layout79h.level!=level27||layout79h.width!=adv){
        layout79h.level=level27;layout79h.width=adv;
        for(int pass=0;pass<=6;pass++){
            layout79h.size=23.f-pass;
            layout79h.pitch=23-pass;
            layout79h.span=530+pass*30;
            layout79h.rows=wrap79h(body,layout79h.span,layout79h.size);
            if(layout79h.rows*layout79h.pitch<=398)break;
        }
        if(layout79h.rows*layout79h.pitch>398){
            layout79h.rows=wrap79h(body,828,15);
            layout79h.size=15;layout79h.pitch=15;layout79h.span=828;
            if(layout79h.rows>26)layout79h.rows=26;
        }
        char msg[144];snprintf(msg,sizeof msg,"DIFF79H level=%d pl=%d bytes=%u lines=%d pitch=%d span=%d plain=%d",
            level27,data79h,(unsigned)strlen(d->body),layout79h.rows,layout79h.pitch,layout79h.span,!!plain418);
        runtime_console_line(msg);
    }
    int w=layout79h.span,x=(960-w)/2,h=layout79h.rows*layout79h.pitch;
    if(h<210)h=210;
    int top=(544-185-h)/2;if(top<8)top=8;
    caption27(x,top,23,w,0,MENU_IDLE47,title,1);
    vita2d_texture *font=menu_font418(MENU_TEXT_INFO);
    for(int i=0;i<layout79h.rows;i++){
        const char *s=layout79h.line[i];
        int y=top+44+i*layout79h.pitch;
        drawtext27(font,adv,x+1,y+1,layout79h.size,0xff0a0a0au,s);
        drawtext27(font,adv,x,y,layout79h.size,0xfff5f5f5u,s);
    }
    for(int k=0;k<2;k++)
        caption27(x,top+64+h+k*33,23,w,0,sel==k?0xff4b4bffu:MENU_IDLE47,k?back:ok,1);
    finish21(1);return 2;
}

static const char *day_name86(int day){
    if(campaign27!=3)return day21(day);
    if(two_weeks600&&day<7)return day21(day);
    if(two_weeks600)day-=7;
    if(day==5)return L27("Развязка","The Showdown");
    if(day==6)return L27("Апокалипсис","The Apocalypse");
    if(!two_weeks600)return day21(day);
    static const char *ru[]={"Понедельник (2нд.)","Вторник (2нд.)","Среда (2нд.)","Четверг (2нд.)","Пятница (2нд.)"};
    static const char *en[]={"2nd Monday","2nd Tuesday","2nd Wednesday","2nd Thursday","2nd Friday"};
    return (unsigned)day<5?L27(ru[day],en[day]):"";
}
static void set_day86(int day){
    if(!day_available86()||(unsigned)day>=(unsigned)days86())return;
    day_choice86=day;
    if(day){skip28=0;}
}
enum {DIFF86,DAY86,HOLIDAY86,EXTRA86,CLASSIC86,SKIP86,PLAY86,BACK86};
static int start_action86(int row){
    if(!row--)return DIFF86;
    if(day_available86()&&!row--)return DAY86;
    if(holiday86&&!row--)return HOLIDAY86;
    if(enhanced_row212()>=0&&!row--)return EXTRA86;
    if(campaign27!=3&&!row--)return CLASSIC86;
    if(!row--)return SKIP86;
    return row?BACK86:PLAY86;
}
static const char *title86(void){
    if(campaign27==1)return L27("Апокалиптичные Выходные","Apocalypse Weekend");
    if(campaign27==3)return two_weeks600?L27("Две недели в Раю","Two Weeks in Paradise"):L27("Потерянный Рай","Paradise Lost");
    return campaign28(campaign27);
}
static const char *hint86(int item){
    switch(item){
    case DAY86:return L27("Выбрать день, с которого вы начнете игру.\nВНИМАНИЕ: Достижения за прохождение игры не будут открыты, если вы начнете игру не с первого дня!","Select day you want to start the game with.\nNOTICE: Achievements for beating the game in certain ways cannot be unlocked when you don't start from the first day.");
    case DIFF86:return L27("Выбрать сложность.\nНевозможно изменить после старта игры!","Sets game difficulty.  Cannot be changed after game begins.");
    case HOLIDAY86:return L27("Играть без особых праздничных событий.","Starts a new game without any special holiday events.");
    case EXTRA86:return L27("В этом режиме вам с самого начала будет доступно больше оружия и полезных вещей,  а также появятся различные улучшения!\nВНИМАНИЕ: Достижения за скоростное прохождение игры не будут открыты в этом режиме!","This mode has more power-ups, several enhanced weapons, and some useful inventory items right from the start.\nNOTICE: Speedrun achievements cannot be unlocked in this mode.");
    case CLASSIC86:return L27("Отключить часть обновленного контента, чтобы придать игре атмосферу 2003 года!","Disables some of the updated content to give that early 2003 feel.");
    case SKIP86:return L27("Пропустить вступительный ролик и сразу начать игру.","Skips intro movie and immediately begins the game.");
    case PLAY86:return campaign27==1?L27("Играть с субботы по воскресенье.","Play Saturday and Sunday only."):campaign27==2?L27("Играть все семь дней.","Play all seven days."):detail28(campaign27);
    default:return NULL;
    }
}

static void plain86(int x,int y,int size,int limit,uint32_t color,const char *label){
    float width=menu_span418(size,MENU_TEXT_INFO,label);
    float h=width>limit?size*limit/width:size;
    drawtext27(menu_font418(MENU_TEXT_INFO),menu_widths418(MENU_TEXT_INFO),x,y+(size-h)*.5f,h,color,label);
}
static void combo86(int y,int focused,const char *label){
    solid(480,y,202,26,0xfff5f4efu);
    solid(480,y,201,25,0xff2c3543u);
    solid(482,y+2,198,21,0xffe9edf0u);
    plain86(483,y-1,23,179,0xff000000u,label);
    solid(664,y+2,16,22,0xff2a374bu);
    solid(664,y+2,15,20,0xffcdd8deu);
    solid(666,y+4,13,17,0xff5e7085u);
    solid(667,y+5,11,15,0xff7b8c9fu);
    for(int i=0;i<5;i++)solid(668+i,y+11+i,9-2*i,1,focused?0xff000000u:0xff231811u);
}
static void dropdown86(int y,int n,const char *(*name)(int)){
    int pitch=21,h=n*pitch+8,top=y+26;
    if(top+h>542)top=542-h;
    solid(480,top,202,h,0xff101010u);
    solid(481,top+1,200,h-2,0xff777777u);
    solid(483,top+3,196,h-6,0xffd7dddeu);
    for(int i=0;i<n;i++){
        int ty=top+4+i*pitch;
        if(i==list86)solid(484,ty,194,pitch+1,0xff7777e7u);
        plain86(487,ty-1,20,188,0xff000000u,name(i));
    }
}
static void notice86(int y,const char *text){
    if(!text)return;
    layout79h.level=-1;
    layout79h.width=menu_widths418(MENU_TEXT_INFO);
    int n=0,size=23,pitch=23;
    do{
        n=wrap79h(text,475,size);
        pitch=size;
        if(y+n*pitch<=542||size<=15)break;
        size--;
    }while(1);
    for(int i=0;i<n&&i<32&&y+pitch<=544;i++,y+=pitch){
        const char *line=layout79h.line[i];
        plain86(246,y+1,size,475,0xff0a0a0au,line);
        plain86(245,y,size,475,0xffc0c0c0u,line);
    }
}
static int start_menu86(int sel,int paint){
    int count=0;
    while(start_action86(count)!=BACK86)count++;
    if(!paint)return count;
    const char *labels[]={L27("Сложность","Difficulty"),L27("Выбрать день","Select Day"),L27("Без праздников","No Holidays"),
        L27("Расширенная игра","Enhanced Game"),L27("Классическая игра","Classic Mode"),
        L27("Пропустить интро","Skip Intro"),L27("Старт","Start"),L27("Назад","Back")};
    const int checked[]={0,0,no_holidays600,enhanced212,classic28,skip28,0,0};
    int step=campaign27==3?40:35;
    int days=day_available86();
    int y=104+(70-(count-2-days)*step-47*days)/2;
    shell_back212(0,1);
    caption27(278,y+20,30,405,0,MENU_IDLE47,title86(),1);
    y+=75;
    int field=y+4;
    for(int i=0;i<=count;i++){
        int item=start_action86(i),box=item>DAY86&&item<PLAY86;
        int disabled=(item==SKIP86&&day_choice86)||(item==EXTRA86&&level27>=13);
        uint32_t color=disabled?0xff555555u:i==sel?0xff4b4bffu:MENU_IDLE47;
        caption27(278,y,box?19:24,item<PLAY86?198:405,0,color,labels[item],1);
        if(item==DIFF86)combo86(field,i==sel,difficulty28());
        else if(item==DAY86)combo86(y+4,i==sel,day_name86(day_choice86));
        else if(box)checkbox91(480,y+7,checked[item],disabled);
        y+=box?step:47;
    }
    if(why27)menu_notice47(y,540,why27,1);
    else notice86(y,hint86(start_action86(sel)));
    if(list86>=0){
        if(start_action86(sel)==DAY86)dropdown86(field+47,days86(),day_name86);
        else dropdown86(field,levels86(),difficulty_name413);
    }
    finish21(1);
    return count+1;
}
