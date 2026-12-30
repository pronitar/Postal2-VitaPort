// Tap either bottom tab, then tap or slide to an owned item. Only the
// initiating contact is tracked. Revalidate the ID in the live pawn inventory.
typedef struct {unsigned id;int group,offset,amount,max,active;char icon[48],cls[48],title[112];} Pick65;
_Static_assert(sizeof(Pick65)==232,"selector ABI");
static Pick65 list65[96];
static int np65,open65,mode65,refresh65,hover65=-1,finger65=-1,from65=-1,armed65,pending65;
static unsigned chosen65;
static int page65[10];
static void close65(void){
    np65=open65=mode65=refresh65=armed65=pending65=0;hover65=finger65=from65=-1;
    memset(page65,0,sizeof page65);
}
static int query65_impl(unsigned *id){
    if(pending65){int m=pending65;*id=chosen65;close65();return -m;}
    if(refresh65){refresh65=0;return mode65;}
    return 0;
}
int query65(unsigned *id){return query65_impl(id);}
void offer65(const Pick65 *items,unsigned n){
    if(!items||n>96){close65();return;}
    memcpy(list65,items,n*sizeof(Pick65));np65=n;
}
enum { tabLeft85=336, tabPitch85=144, tabY85=500, tabHeight85=36 };
static int tab65(int x,int y){
    return y>=tabY85-4&&y<544&&x>=tabLeft85&&x<tabLeft85+2*tabPitch85?(x<480?1:2):0;
}
static int group65(const Pick65 *p){
    if(mode65==2)return (unsigned)p->group<4?p->group:3;
    return p->group==0?9:(p->group-1)%10;
}
static int count65(int g){int n=0;for(int i=0;i<np65;i++)if(group65(list65+i)==g)n++;return n;}
static void cell_rect65(int g,int j,int *x,int *y,int *w,int *h){
    if(mode65==2){*x=193+82*j;*y=110+81*g;*w=78;*h=77;}
    else{*x=40+88*g;*y=390-67*j;*w=84;*h=64;}
}
static int hit65(int x,int y){
    int seen[10]={0};
    for(int i=0;i<np65;i++){
        int g=group65(list65+i),j=seen[g]++-page65[g],l,t,w,h;
        if(j<0||j>=(mode65==2?7:5))continue;
        cell_rect65(g,j,&l,&t,&w,&h);
        if(x>=l&&x<l+w&&y>=t&&y<t+h)return i;
    }
    return -1;
}
static int touch65(const SceTouchData *d){
    if(!enabled65||fx30.hide){close65();return 0;}
    const SceTouchPanelInfo *a=&pad28.area;
    int w=a->maxDispX-a->minDispX+1,h=a->maxDispY-a->minDispY+1;
    const SceTouchReport *p=NULL;
    if(finger65>=0){for(int i=0;i<d->reportNum;i++)if(d->report[i].id==finger65)p=&d->report[i];}
    else if(d->reportNum==1)p=d->report;
    if(!p){
        if(finger65<0)return open65;
        if(!d->reportNum&&hover65>=0&&hover65<np65&&armed65){
            chosen65=list65[hover65].id;pending65=mode65;open65=0;
        }else if(!d->reportNum&&from65==0&&!armed65)close65();
        else if(d->reportNum)close65();
        hover65=finger65=from65=-1;armed65=0;
        return 1;
    }
    int x=(p->x-a->minDispX)*960/w,y=(p->y-a->minDispY)*544/h,tab=tab65(x,y);
    if(finger65<0){
        if(pad28.zone[p->id]||(!open65&&!tab))return 0;
        finger65=p->id;from65=tab;
        if(tab){
            if(tab==mode65){close65();pad28.wait_clear=1;return 1;}
            mode65=tab;open65=refresh65=1;np65=0;memset(page65,0,sizeof page65);return 1;
        }
        if(mode65==2&&y>=110&&y<434&&(x<193||x>=767)){
            int g=(y-110)/81,limit=count65(g)-7;
            if(limit>0){page65[g]=(page65[g]+(x<193?limit:1))%(limit+1);from65=3;return 1;}
        }
        if(mode65==1&&y>=40&&y<121&&x>=40&&x<920){
            int g=(x-40)/88,limit=count65(g)-5;
            if(limit>0){page65[g]=(page65[g]+1)%(limit+1);from65=3;return 1;}
        }
    }
    if(from65!=3){hover65=hit65(x,y);if(hover65>=0)armed65=1;}
    return 1;
}
static void draw_pick65(void){
    if(!enabled65||fx30.hide||panel_open||vend410.active)return;
    for(int i=0;i<2;i++){
        int x=tabLeft85+i*tabPitch85+2;
        solid(x,tabY85,tabPitch85-4,tabHeight85,mode65==i+1?0xc01010a0:0x85050505);
        caption27(x+70,tabY85+7,17,130,.5f,0xffeeeeee,i?L27("Инвентарь","Inventory"):L27("Оружие","Weapons"),1);
    }
    if(!open65)return;
    if(mode65==2){
        if(invbox65)vita2d_draw_texture_tint_scale(invbox65,142,107,676.f/64,328.f/64,0xdfffffff);
        else solid(142,107,676,328,0xcf080808);
        for(int i=0;i<4;i++)if(count65(i)>7){
            caption27(167,135+81*i,22,36,.5f,CREAM,"<",1);caption27(793,135+81*i,22,36,.5f,CREAM,">",1);
        }
    }else{
        for(int i=0;i<10;i++){
            char s[8];snprintf(s,sizeof s,"%d",(i+1)%10);
            caption27(82+i*88,455,16,56,.5f,CREAM,s,1);
            if(count65(i)>5)caption27(82+i*88,61,17,76,.5f,CREAM,"...",1);
        }
    }
    int seen[10]={0};
    for(int i=0;i<np65;i++){
        Pick65 *p=list65+i;int g=group65(p),j=seen[g]++-page65[g],x,y,w,h;
        if(j<0||j>=(mode65==2?7:5))continue;
        cell_rect65(g,j,&x,&y,&w,&h);
        if(mode65==1&&cell65)vita2d_draw_texture_tint_scale(cell65,x,y,w/128.f,h/64.f,0xeaffffff);
        else solid(x,y,w,h,0xb6151515);
        if(p->active||hover65==i)solid(x,y,w,h,hover65==i?0x58ffffff:0x341e1eff);
        char key[80];const char *id=p->icon;
        if(!sprite22(id))id=item_icon22(p->cls,mode65==2,key,sizeof key);
        Sprite22 *sp=sprite22(id);
        if(mode65==2&&special_icon85(p->cls,x+w*.5f,y+2,h-20.f)){
            // Amount and the selection highlight still use the standard layout.
        }else if(sp&&sp->ow&&sp->oh){
            float scale=fminf((w-6.f)/sp->ow,(h-20.f)/sp->oh);
            tile26(id,x+(w-scale*sp->ow)/2.f,y+(h-16.f-scale*sp->oh)/2.f,sp->ow*scale,sp->oh*scale,0xffffffff);
        }else caption27(x+w/2.f,y+15,14,w-5,.5f,CREAM,p->title,1);
        if(p->amount>=0){
            char n[18];snprintf(n,sizeof n,"%d",p->amount);caption27(x+w-4,y+h-20,13,w-9,1,CREAM,n,0);
            if(p->max>0){solid(x+3,y+h-5,w-6,3,0xe1212121);solid(x+3,y+h-5,(w-6)*clamp((float)p->amount/p->max,0,1),3,0xe1008200);}
        }
    }
    if(hover65>=0&&hover65<np65)caption27(480,29,21,694,.5f,CREAM,list65[hover65].title,1);
    if(!np65)caption27(480,260,21,694,.5f,CREAM,L27("Пусто","Empty"),1);
}
