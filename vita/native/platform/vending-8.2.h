typedef struct {int price,amount,stock;char name[96];} VendRow410;
typedef struct {
    int active,count,selected,money,status;
    VendRow410 rows[32];char description[256],icon[64];int inventory,cola;char art[36][96];
} VendPanel410;
_Static_assert(sizeof(VendPanel410)==7260 && sizeof(VendRow410)==108,"Vending VM ABI");
typedef struct {char key[48];uint32_t w,h,offset;} VendEntry410;
static VendPanel410 vend410;
static struct {vita2d_texture *t;unsigned w,h;} vend_tex410[36];
static int vend_kind410;
static char vend_keys65[36][96];
static unsigned vend_hold410;
// Postal2Holidays.LeprechaunGaryInteraction defaults, framed in a centred 4:3 canvas.
typedef struct {float x,y,w,h,tx,ty;} Wish86;
static Wish86 wish_rect86(int i){
    static const float pos[5][3]={
        {.025f,.025f,2.2f},{.225f,.125f,2.2f},{.125f,.225f,2.4f},
        {.075f,.325f,1.75f},{.5f,.9f,1.8f}
    };
    const float s=544.f/768.f,canvas=1024.f*s;
    float x=(960.f-canvas)*.5f+pos[i][0]*canvas,y=pos[i][1]*544.f;
    return (Wish86){x,y,256.f*s*pos[i][2],64.f*s,x+(i==4?.035f:.025f)*canvas,y+.0175f*544.f};
}
// -1 waits for the opening gesture or a multi-touch to clear. 5 means no hover.
static int wish_touch86=-1,wish_hover86=5;
static unsigned wish_input86(unsigned action){
    int x=0,y=0,contact=menu_contact29(&x,&y);
    if(action || contact<0){
        unsigned result=action?action:(wish_touch86==1?21u:0u);
        wish_touch86=-1;
        return result;
    }
    if(!contact){
        unsigned result=wish_touch86==1&&wish_hover86<5?32u+wish_hover86:0u;
        wish_touch86=0;
        return result;
    }
    if(wish_touch86<0)return 0;
    wish_touch86=1;
    wish_hover86=5;
    for(int i=0;i<5;i++){
        Wish86 r=wish_rect86(i);
        if(x>r.x&&x<r.x+r.w&&y>r.y&&y<r.y+r.h)wish_hover86=i;
    }
    return wish_hover86==vend410.selected?0u:16u+wish_hover86;
}
void vend_set410(const VendPanel410 *p){
    if(p && p->active && p->count>=0 && p->count<=32 && p->selected>=0 && p->selected<=p->count){
        if(p->active==2&&vend410.active!=2)wish_touch86=-1;
        vend410=*p;
    }else vend410.active=0;
}
static unsigned vend_input410(unsigned buttons,unsigned pressed){
    if(!vend410.active)return 0;
    vend_hold410=buttons;
    unsigned action=0;
    if(pressed&(SCE_CTRL_START|SCE_CTRL_CIRCLE|SCE_CTRL_TRIANGLE))action=4;
    else if(pressed&SCE_CTRL_UP)action=1;
    else if(pressed&SCE_CTRL_DOWN)action=2;
    else if(pressed&SCE_CTRL_LEFT)action=5;
    else if(pressed&SCE_CTRL_RIGHT)action=6;
    else if(pressed&SCE_CTRL_CROSS)action=3;
    if(vend410.active==2)action=wish_input86(action);
    return 0x80000000u|action;
}
static void vend_free410(unsigned first){
    for(unsigned i=first;i<36;i++){
        if(vend_tex410[i].t)vita2d_free_texture(vend_tex410[i].t);
        vend_tex410[i].t=NULL;
    }
    vend_kind410=0;
}
static void vend_assets410(void){
    if(vend410.active==2){
        if(vend_kind410==2)return;
        if(vend_kind410)vend_free410(0);
        vend_kind410=2;
        Image65 job={0};
        vend_tex410[1].t=job65(&job,"P2ETextures.VendingMachine.button_bg",256,64);
        if(vend_tex410[1].t&&retail_art65(root500(),&job,1)!=1){
            vita2d_free_texture(vend_tex410[1].t);
            vend_tex410[1].t=NULL;
        }
        return;
    }
    if(vend410.active!=1){if(vend_kind410)vend_free410(0);return;}
    unsigned count=4+(unsigned)vend410.count;
    if(vend_kind410==1&&!memcmp(vend_keys65,vend410.art,count*96))return;
    if(vend_kind410)vend_free410(0);
    vend_kind410=1;
    memcpy(vend_keys65,vend410.art,sizeof vend_keys65);
    static const char *standard[]={"P2ETextures.VendingMachine.ATF_screen_bg","P2ETextures.VendingMachine.button_bg","xVendingTex.Vending.button_bg256x256","P2ETextures.VendingMachine.cash_bg"};
    static const unsigned sizes[][2]={{512,384},{256,64},{256,256},{256,96},{128,128}};
    Image65 jobs[36]={0};
    for(unsigned i=0;i<count;i++){
        const char *path=vend410.art[i];
        if(!*path&&i<4)path=vend410.cola&&i==0?"xVendingTex.Vending.Cola_screen_bg":vend410.cola&&i==3?"xVendingTex.Vending.cash_bg":standard[i];
        unsigned k=i<4?i:4,w=sizes[k][0],h=sizes[k][1];
        vend_tex410[i].w=w;vend_tex410[i].h=h;
        vend_tex410[i].t=job65(&jobs[i],path,w,h);
    }
    retail_art65(root500(),jobs,count);
    for(unsigned i=4;i<count;i++){
        // Keep the original icon proportions, independent of atlas sizing.
        if(jobs[i].width>jobs[i].height)vend_tex410[i].w=256;
        if(jobs[i].width<jobs[i].height)vend_tex410[i].h=256;
    }
}
static void vend_art410(unsigned i,int x,int y,int w,int h,unsigned color){
    if(i==4){if(vend410.selected<0 || vend410.selected>=vend410.count)return;i+=vend410.selected;}
    vita2d_texture *t=vend_tex410[i].t;
    if(t)vita2d_draw_texture_tint_scale(t,x,y,(float)w/vita2d_texture_get_width(t),(float)h/vita2d_texture_get_height(t),color);
    else if(i<4)solid(x,y,w,h,(color&0xff000000)|(i==0?0x0025352bu:0x00151515u));
}
static const char *vend_label410(const char *s,const char *detail){
    if(english27)return detail?detail:s;
    static const char *const pairs[][3]={
        {"Shock Rocket","Электрошокер","Для самообороны. Или если тебе такое нравится."},
        {"Old Faithful Combat Pistol","Пистолет «Старина»","Парни нарываются? Угости их свинцом!"},
        {"Pistol Cartridges","Патроны для пистолета","Патроны .50 Action Express."},
        {"Mansweeper Riot Gun","Помповый дробовик","На тебя идёт разъярённая толпа? Разгони её парой залпов!"},
        {"Shotgun Shells","Патроны для дробовика","Патроны 12-го калибра."},
        {"Gasoline","Бензин","Свинца в нём точно нет."},
        {"Crackola","Крэкола","Удваивает твою огневую мощь!"},
        {"Machine Pistol","Автоматический пистолет","Стреляет очередями и помещается в кармане."},
        {"Machine Pistol Cartridges","Патроны 9 мм","Патроны 9x19 мм Парабеллум."},
        {"Machine Gun","Автомат","Давай, ты же хочешь."},
        {"MachineGun Cartridges","Патроны для автомата","Патроны 5,56x45 мм."},
        {"Grenades","Гранаты","Удаляет пни за один раз. Внимание! В пищу не употреблять."},
        {"Submachine Gun","Пистолет-пулемёт","Наркоторговцы ненавидят. Спецназ одобряет."},
        {"SMG Cartridges","Патроны для ПП","Патроны 9x19 мм Парабеллум."},
        {"Molotov Cocktail","Коктейль Молотова","Для бунтаря со скромным бюджетом."},
        {"Pappy's Pride","Охотничья винтовка","Сурков валит наповал. Джетро."},
        {"Hunting Rifle cartridges","Патроны для винтовки","Патроны .30-06."},
        {"Rocket Launcher","Ракетница","На случай, если ты разозлил слишком многих."},
        {"Rocket Fuel","Ракетное топливо","Топливо для реактивных гранат."},
        {"Napalm Launcher","Напалмомёт","Сорняки исчезнут в два счёта!"},
        {"Napalm Cannisters","Баллоны с напалмом","Баллоны с напалмом."},
        {"Flashbang Grenades","Светошумовые гранаты","Ослепи их и бери тёпленькими."},
        {"Beanbag Gun","Травматическое ружьё","На случай, если разъярённая толпа — твои родные и друзья."},
        {"Beanbag","Травматические патроны","Мешочек со свинцовой дробью."},
        {"Dildo","Фаллоимитатор","Здесь должна быть неприличная шутка."},
        {"Lever Action Shotgun","Рычажный дробовик","Легко спрятать. Удобно разбираться с врагами."},
        {"Revolver","Револьвер","Разбуди в себе стрелка."},
        {"Revolver Cartridges","Патроны для револьвера","Патроны .357 Магнум."},
        {"Katana","Катана","Что значит «катана»? Японский меч."},
        {"Weed Whacker","Газонокосилка",""},
    };
    for(unsigned j=0;j<sizeof pairs/sizeof pairs[0];j++)
        if(!strcasecmp(pairs[j][0],s))return pairs[j][detail?2:1];
    return detail?detail:s;
}
static void vend_desc410(const char *description){
    const char *p=description;
    for(int row=0;row<4&&*p;row++){
        char part[128];const char *q=p,*space=NULL;float width=0;
        while(*q&&*q!='\n'&&*q!='\r'&&q-p<119){
            if(*q==' ')space=q;
            const char *next=q;unsigned ch=glyph(&next);
            width+=(fancy27?widths27:advances)[ch]*13.f/23.f;
            if(width>285.f){if(space&&space>p)q=space;break;}
            q=next;
        }
        if(q>p){memcpy(part,p,(size_t)(q-p));part[q-p]=0;caption27(516,272+16*row,13,287,0,0xffffffff,part,1);}
        if(q==p&&*q!='\n'&&*q!='\r')break;
        p=q;while(*p==' '||*p=='\r'||*p=='\n')p++;
    }
}
static void vend_draw410(void){
    if(!vend410.active)return;
    if(vend410.active==2){
        const char *rows[5]={
            L27("Хочу член размером со слона","I wish I had an elephant sized dick"),
            L27("Хочу быть самым горячим в городе","I wish to be the hottest guy in town"),
            L27("Чтобы горячие сучки лизали мои яйца","I wish for hot bitches to work my balls"),
            L27("Хочу бесконечные желания","I wish for infinite wishes"),
            L27("Эх... Решу позже","Eh... I'll decide later")
        };
        for(int i=0;i<5;i++){
            Wish86 r=wish_rect86(i);
            vita2d_texture *bg=vend_tex410[1].t;
            if(bg)vita2d_draw_texture_tint_scale(bg,r.x,r.y,r.w/256.f,r.h/64.f,0xffffffff);
            else solid(r.x,r.y,r.w,r.h,0xff121212);
            // Fancy48 mapped to the port's 23-unit glyph atlas, measured at 960x544.
            drawtext27(fancy27?fancy27:font21,fancy27?widths27:advances,r.tx,r.ty,
                       17.3f,i==vend410.selected?0xff0000ff:0xffffffff,rows[i]);
        }
        return;
    }
    const VendPanel410 *v=&vend410;
    const unsigned white=0xffffffff,red=0xff0000ff;
    vend_art410(0,117,0,726,544,white);
    if(!vend_tex410[0].t)caption27(296,28,34,320,.5f,white,v->cola?"CRACKOLA":"ATF-R-US",1);
    const int first=v->selected<6?0:(v->selected>=v->count?v->count:v->selected+1)-6;
    for(int i=first;i<v->count&&i<first+6;i++){
        const VendRow410 *r=&v->rows[i];int y=122+(int)((i-first)*54.4f+.5f);
        int dim=r->stock==255||v->money<r->price;
        vend_art410(1,136,y,326,46,dim?0x66ffffff:white);
        caption27(161,y+9,18,285,0,i==v->selected?red:dim?0x77ffffff:white,vend_label410(r->name,NULL),1);
    }
    char text[100];
    vend_art410(3,498,14,327,90,white);
    snprintf(text,sizeof text,"%d",v->money);
    caption27(621,30,44,180,0,white,text,1);
    vend_art410(2,499,108,324,318,white);
    if(v->selected<v->count){
        const VendRow410 *r=&v->rows[v->selected];
        unsigned ii=4+(v->selected>=0&&v->selected<v->count?v->selected:0);
        int w=vend_tex410[ii].w>vend_tex410[ii].h?182:vend_tex410[ii].w<vend_tex410[ii].h?45:91;
        vend_art410(4,516,136,w,91,white);
        caption27(516,244,20,292,0,white,vend_label410(r->name,NULL),1);
        vend_desc410(vend_label410(r->name,v->description));
        if(r->stock==255)snprintf(text,sizeof text,"%s",L27("РАСПРОДАНО","SOLD OUT"));
        else if(r->stock)snprintf(text,sizeof text,L27("В автомате %d шт.","%d in stock"),r->stock);
        else text[0]=0;
        if(*text)caption27(516,344,16,292,0,white,text,1);
        if(r->amount>0)snprintf(text,sizeof text,L27("%d шт. за $%d","%d for $%d"),r->amount,r->price);
        else snprintf(text,sizeof text,L27("Цена  $%d","Price: $%d"),r->price);
        caption27(516,362,18,292,0,white,text,1);
        if(v->status==2)snprintf(text,sizeof text,"%s",v->money<r->price?L27("Не хватает денег","Not enough cash"):L27("Покупка недоступна","Cannot purchase"));
        else if(v->inventory<0)snprintf(text,sizeof text,"%s",L27("Оружия нет в инвентаре","Weapon is currently not owned"));
        else if(r->amount>0||v->cola)snprintf(text,sizeof text,L27("В инвентаре %d","%d in inventory"),v->inventory);
        else snprintf(text,sizeof text,L27("Заряжено %d","Ammo currently loaded: %d"),v->inventory);
        caption27(516,384,18,295,0,v->status==2?red:white,text,1);
    }
    vend_art410(1,498,435,327,46,white);
    caption27(509,437,14,305,0,white,L27("Вверх / вниз   Выбор       X   Купить","Up / Down   Select        X   Buy"),1);
    caption27(509,456,14,305,0,white,L27("Влево / вправо   Листать     O   Назад","Left / Right   Scroll        O   Back"),1);
    vend_art410(1,498,490,327,46,white);
    caption27(661,494,30,302,.5f,v->selected==v->count?red:white,L27("ВЫХОД","EXIT MENU"),1);
}
