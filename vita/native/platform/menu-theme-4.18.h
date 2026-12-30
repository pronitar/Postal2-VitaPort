/* A slot uses one focus target for both lines. No disk reads during painting. */
static void menu_slot47(int x,int y,int w,int selected,const char *label,int index){
    const Slot47 *s=&menu_slots47[index];
    int state=menu_states47[index];
    if(state<=0){
        menu_row47(x,y,w,selected,label,state<0?L27("Ошибка чтения","Unreadable"):L27("Пусто","Empty"));
        return;
    }
    char when[64];
    snprintf(when,sizeof when,"%s%s  %s",s->backup?L27("Копия   ","Backup   "):"",s->date,s->time);
    MenuTextRole418 role=selected?MENU_TEXT_SELECTED:MENU_TEXT_ACTION;
    shell_row212(x,y,24,218,selected,label);
    menu_text418(x+w,y,24,w-236,1,role,s->location);
    menu_text418(x,y+29,19,w/2-4,0,role,campaign28(s->campaign));
    menu_text418(x+w,y+29,19,w/2-4,1,role,when);
}

// MenuLoadSave: nonempty special slot first, then newest manual saves.
// Keep the original file index separate from the highlighted row.
static int load_order413[4],load_count413;
static void load_rows413(void){
    int special=menu_states47[3]!=0;
    load_count413=special;
    if(special)load_order413[0]=3;
    for(int i=0;i<3;i++){
        int j=load_count413++;
        while(j>special){
            int k=load_order413[j-1];
            if((menu_states47[k]!=0)>(menu_states47[i]!=0)||
               ((menu_states47[k]!=0)==(menu_states47[i]!=0)&&menu_slots47[k].modified413>=menu_slots47[i].modified413))break;
            load_order413[j--]=k;
        }
        load_order413[j]=i;
    }
}
static const char *campaign_name413(int c){
    if(c==1)return L27("Апокалиптичные Выходные","Apocalypse Weekend");
    if(c==2)return L27("Неделя в Раю","A Week In Paradise");
    if(c==3)return L27("Потерянный Рай","Paradise Lost");
    return "POSTAL 2";
}
static void load_slot413(int index,int y,int selected){
    const Slot47 *s=&menu_slots47[index];
    int state=menu_states47[index];
    const char *prefix=index==3?L27("<Автосохр.> ","<Auto Save> "):"";
    MenuTextRole418 role=selected?MENU_TEXT_DENSE_SELECTED:MENU_TEXT_DENSE;
    char text[384],when[48];
    if(state<=0){
        snprintf(text,sizeof text,"%s%s",prefix,state<0?L27("Ошибка чтения","Unreadable"):L27("<пусто>","<empty>"));
        menu_text418(115,y,16,730,0,role,text);
        return;
    }
    if(s->date[0]){
        snprintf(when,sizeof when,"%.4s-%.2s-%.2s : %.5s",s->date+6,s->date+3,s->date,s->time);
        menu_text418(845,y,16,211,1,role,when);
    }
    snprintf(text,sizeof text,"%s%s%s%s%s%s%s - ",prefix,
        s->backup?L27("<Копия> ","<Backup> "):"",s->day413?day21(s->day413-1):"",s->day413?" - ":"",s->location,
        s->difficulty413>=0?" - ":"",s->difficulty413>=0?difficulty_name413(s->difficulty413):"");
    const char *mode=campaign_name413(s->campaign);
    int chars=0;
    for(const unsigned char *p=(const unsigned char *)text;*p;p++)chars+=(*p&192)!=128;
    for(const unsigned char *p=(const unsigned char *)mode;*p;p++)chars+=(*p&192)!=128;
    if(chars>57)mode=s->campaign==1?"AW":s->campaign==2?"AWP":s->campaign==3?"PL":"P2";
    size_t used=strlen(text);
    snprintf(text+used,sizeof text-used,"%s",mode);
    menu_text418(115,y,16,507,0,role,text);
}
static void load_menu413(int live,int sel,const char *title,const char *back){
    int filter=!live, special=load_count413==4;
    int pc=filter&&pc_count510>0;
    int y=(544-43-21*(load_count413+special+filter+pc+1)-30)/2;
    shell_back212(live,2);
    menu_text418(480,y,30,730,.5f,MENU_TEXT_ACTION,title);
    y+=43;
    if(filter){
        menu_text418(115,y,16,211,0,(!sel)?MENU_TEXT_DENSE_SELECTED:MENU_TEXT_DENSE,L27("Кампания","Campaign"));
        menu_text418(845,y,16,507,1,(!sel)?MENU_TEXT_DENSE_SELECTED:MENU_TEXT_DENSE,campaign_name413(campaign27));
        y+=21;
    }
    if(pc){
        char value[112];PCSlot510 *s=&pc_files510[pc_index510];
        snprintf(value,sizeof value,"<  Save%d.usa   %s   %d/%d  >",s->number,(char*)s->map,pc_index510+1,pc_count510);
        MenuTextRole418 role=sel==1?MENU_TEXT_DENSE_SELECTED:MENU_TEXT_DENSE;
        menu_text418(115,y,16,211,0,role,L27("С ПК","PC save"));
        menu_text418(845,y,16,507,1,role,value);
        y+=21;filter++;
    }
    for(int i=0;i<load_count413;i++){
        load_slot413(load_order413[i],y,sel==i+filter);
        y+=21+(special&&!i?21:0);
    }
    menu_text418(480,y,19,730,.5f,(sel==load_count413+filter)?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,back);
    if(why27)menu_notice47(y+43,730,why27,1);
    else if(pc&&sel==1)menu_hint47(y+43,730,L27("Влево и вправо — выбор файла. X — загрузить.","Left and Right select a PC save. X loads it."));
    else if(filter&&!sel)menu_hint47(y+43,730,L27("Выберите кампанию стрелками влево и вправо.","Use Left and Right to select the campaign."));
    else if(sel<load_count413+filter)menu_hint47(y+43,730,L27("Загрузить игру из этого слота.","Load the game from this slot."));
}
