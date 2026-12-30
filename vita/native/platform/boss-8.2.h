/* P2HUD.DrawKillJobs, 5100. Use the script's live job order and parameters. */
typedef struct {int hp,full,style; char label[240],path[160],loaded[160];vita2d_texture *art;} Goal73;
static Goal73 goals73[6];
static vita2d_texture *back73;
static int ng73;
void scene_goal73(int i,int hp,int full,int style,const char *label,const char *path){
    if(i<0){ng73=0;return;}
    if(i>=6||full<=0)return;
    while(ng73<i)goals73[ng73++].style=0;
    Goal73 *g=&goals73[i];ng73=i+1;
    g->hp=hp;g->full=full;g->style=style;
    snprintf(g->label,sizeof g->label,"%s",label);
    snprintf(g->path,sizeof g->path,"%s",path);
}
static void free_goals73(void){
    if(back73)vita2d_free_texture(back73);
    for(int i=0;i<6;i++)if(goals73[i].art)vita2d_free_texture(goals73[i].art);
    back73=NULL;ng73=0;memset(goals73,0,sizeof goals73);
}
static void prepare_goals73(void){
    if(!ng73)return;
    Image65 jobs[7]={0};unsigned count=0;
    for(int i=0;i<ng73;i++){
        Goal73 *g=&goals73[i];if(g->style<2)continue;
        if(!back73){back73=job65(&jobs[count],"nathans.Inventory.bloodsplat-1",128,128);if(back73)count++;}
        if(strcmp(g->loaded,g->path)){
            if(g->art){vita2d_wait_rendering_done();vita2d_free_texture(g->art);g->art=NULL;}
            strcpy(g->loaded,g->path);
            g->art=job65(&jobs[count],g->path,64,64);if(g->art)count++;
        }
    }
    if(count)retail_art65(root500(),jobs,count);
}
static void draw_goals73(void){
    for(int i=0;i<ng73;i++){
        Goal73 *g=&goals73[i];if(!g->style||g->full<=0)continue;
        float y=(.120f-.061f+.15f*i)*544.f;
        float f=fminf(1.f,fmaxf(0.f,(float)g->hp/g->full));
        if(g->style==1){
            float w=960.f/2.5f,h=544.f/70.f,x=(960.f-w)/2;
            vita2d_draw_rectangle(x,y,w,h,0xbf000000);
            if(f>0)vita2d_draw_rectangle(x+1,y+1,(w-2)*f,h-2,0xff0000ff);
            if(g->label[0])caption27(x+4.8f,y+h/10.f,17,374,0,0xffffffff,g->label,1);
        }else{
            float x=19.f;
            if(back73)vita2d_draw_texture_scale(back73,x,y,.75f,.75f);
            if(g->art)vita2d_draw_texture_scale(g->art,x+24,y+12,.75f,.75f);
            char text[48];
            if(g->style==2)snprintf(text,sizeof text,"%d%%",(int)(f*100.f));
            else if(g->style==3)snprintf(text,sizeof text,"%d",g->hp);
            else snprintf(text,sizeof text,"%d/%d",g->hp,g->full);
            caption27(x+48,y+61,19,90,.5f,HOT,text,1);
        }
    }
}
