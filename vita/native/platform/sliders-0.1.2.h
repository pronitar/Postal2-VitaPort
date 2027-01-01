/* ShellMenuCW.AddSlider / UWindowHSliderControl. Input and paint share
   the same scale, track endpoints, step, and the checkbox column. */
typedef struct {int *value,lo,hi,step,tick;} Slider012;
typedef struct {int x,w;} SliderAxis012;
static int option_step012(int count){return count>=10?38:count>8?40:42;}
static int option_top012(int count,int step){return (544-100-count*step)/2;}
static int slider_page012(int scr){
    return scr==SOUND27||scr==VIDEO27||scr==INPUT27||scr==SIGHT27;
}
static SliderAxis012 slider_axis012(int scr){
    int area=scr==GAME27?25:(scr==SOUND27||scr==VIDEO27)?40:33;
    int width=((960-188*2)*area+50)/100;
    return (SliderAxis012){960-188-width,width};
}
static Slider012 slider_for012(int scr,int row){
    if(scr==SOUND27&&row>=1&&row<=4){
        static int *const volumes[]={&volume27,&dialog48,&effects48,&music48};
        return (Slider012){volumes[row-1],0,100,5,10};
    }
    if(scr==INPUT27&&row==1)return (Slider012){&sensitivity27,LOOK_MIN020,LOOK_MAX020,5,15};
    if(scr==VIDEO27&&row==0)return (Slider012){&brightness27,50,150,5,10};
    if(scr==SIGHT27&&row==2)return (Slider012){&alpha27,0,100,5,10};
    return (Slider012){0};
}
/* Exact fixed-point scale: 15 units per percent, with 100 gain at 60%. */
enum { LOOK_PERCENT_UNIT020=15, LOOK_BASE020=60*LOOK_PERCENT_UNIT020 };
static int look_percent_units020(int gain){
    if(gain<=LOOK_DEFAULT020)return gain*9;
    return LOOK_BASE020+(gain-LOOK_DEFAULT020)*4;
}
static int look_pick020(int units,int step){
    if(units<=LOOK_BASE020){
        int delta=units-look_percent_units020(LOOK_MIN020);
        return LOOK_MIN020+((delta+9*step/2)/(9*step))*step;
    }
    return LOOK_DEFAULT020+((units-LOOK_BASE020+4*step/2)/(4*step))*step;
}
static int slider_pick012(Slider012 v,SliderAxis012 a,int x){
    int span=a.w-10,dx=x-a.x-5;
    if(dx<=0)return v.lo;
    if(dx>=span)return v.hi;
    if(v.value==&sensitivity27){
        int low=look_percent_units020(v.lo),range=look_percent_units020(v.hi)-low;
        return look_pick020(low+(dx*range+span/2)/span,v.step);
    }
    return v.lo+((dx*((v.hi-v.lo)/v.step)+span/2)/span)*v.step;
}
static void slider_line012(int x,int y,int w,int h){
    if(slider012)vita2d_draw_texture_part_scale(slider012,x,y,12,0,1,2,(float)w,h*.5f);
    else{solid(x,y,w,h/2,0xff484848u);solid(x,y+h/2,w,h/2,0xffdfdfdfu);}
}
static void slider_draw012(int scr,int x,int y,int focus,const char *label,Slider012 v){
    SliderAxis012 a=slider_axis012(scr);
    const int mid=y+19,start=a.x+5,span=a.w-10;
    const int val=*v.value;
    int range=v.hi-v.lo,position=val-v.lo;
    char num[16];
    if(scr==SOUND27){
        if(val%10)snprintf(num,sizeof num,"%d.%d",val/10,val%10);
        else snprintf(num,sizeof num,"%d",val/10);
    }else if(v.value==&sensitivity27){
        const int units=look_percent_units020(val),low=look_percent_units020(v.lo);
        // Convert to the displayed percentage only for the label, never for saved gain.
        snprintf(num,sizeof num,"%d%%",(units+LOOK_PERCENT_UNIT020/2)/LOOK_PERCENT_UNIT020);
        position=units-low;
        range=look_percent_units020(v.hi)-low;
    }else snprintf(num,sizeof num,"%d",val);
    shell_row212(x,y,24,a.x-x-61,focus,label);
    caption27(a.x-9,y+2,21,48,1,0xffa0a0a0u,num,1);
    slider_line012(start,mid-1,span,2);
    if(v.value==&sensitivity27){
        for(int t=0;t<range;t+=v.tick*LOOK_PERCENT_UNIT020)
            slider_line012(start+(t*(span-1)+range/2)/range,mid-4,1,8);
        slider_line012(start+span-1,mid-4,1,8);
    }else for(int t=0;t<=range;t+=v.tick)
        slider_line012(start+(t*(span-1)+range/2)/range,mid-4,1,8);
    int thumb=a.x+(position*span+range/2)/range;
    if(slider012)vita2d_draw_texture_part_scale(slider012,thumb,mid-7,0,0,10,14,1.f,1.f);
    else{
        solid(thumb,mid-7,10,14,0xff333333u);
        solid(thumb,mid-7,9,13,0xffeeeeeeu);
        solid(thumb+2,mid-5,6,10,0xffa9a9a9u);
    }
}
