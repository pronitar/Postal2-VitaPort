#ifndef POSTAL_SLOTS47_H
#define POSTAL_SLOTS47_H
typedef struct {
    char location[128], date[16], time[16];
    int campaign, backup, day413, difficulty413;
    unsigned long long modified413;
} Slot47;
#ifdef SLOT_PREVIEW47
static int slot_read47(int campaign,int slot,int english,Slot47 *out);
#else
#include <stdio.h>
#include <string.h>
#ifndef SLOT_HOST47
#include <psp2/io/stat.h>
#include <psp2/rtc.h>
#endif
// Inline arrays avoid absolute string pointer relocations on Vita.
// PC 5100 LevelInfo titles checked against Steam and localized .int files.
// See qa-4.16/slots/titles.cjs for untitled levels and cutscenes.
static const struct {char key[40], ru[80], en[64];} slot_names47[]={
    {"brewery","Пивоварня","Brewery"},
    {"bridge","Мост","The Bridge"},
    {"church","Церковь и кладбище","Church and Cemetery"},
    {"compound","Компаунд","Compound"},
    {"cowpasture","Коровье пастбище","Cow Pasture"},
    {"dogpound","Собачий приют","Dog Pound"},
    {"eastmall","Супермаркет","East Mall"},
    {"elephantpreserve","Слоновий заповедник","Elephant Preserve"},
    {"estates","Цыплячье Поместье","Chicken Queen Estates"},
    {"forest","Лес","Forest"},
    {"gayfish","Офис издательства","Publisher Office Complex"},
    {"gayfish2","Офис издательства","Publisher Office Complex"},
    {"greenbelt1","Парк","Greenbelt"},
    {"greenbelt2","Район завода напалма","Napalm Factory Exterior"},
    {"highlands","Район ж/д станции","Trainyard Area"},
    {"homeatnight","Дома ночью","Home at Night"},
    {"hospital","Больница","The Hospital"},
    {"industry","Район клиники","Clinic Area"},
    {"industry2","Промзона","Industrial Area"},
    {"junkyard","Свалка","Junkyard"},
    {"library1","Библиотека","Library"},
    {"library2","Горящая библиотека","Burning Library"},
    {"lowerparadise","Нижняя часть города","Lower Paradise"},
    {"lowerparadise2","Нижняя часть города","Lower Paradise"},
    {"lowerparadise3","Нижняя часть города","Lower Paradise"},
    {"militarybase","Военная база","Military Base Stockade"},
    {"militarybase2","Военная база, ч.2","Military Base Part Two"},
    {"militarybase3","Военная база, ч.3","Military Base Part Three"},
    {"militarybase4","Военная база, ч.4","Military Base Part Four"},
    {"napalm","Завод напалма","Napalm Factory Interior"},
    {"parade","Площадка для парадов","Earl's Elephant Farm"},
    {"parcelcenter","Почта","Parcelcenter"},
    {"police","Полиция","Police Station"},
    {"rwsblock","Офисный комплекс","Office Complex"},
    {"slaughterhouse","Мир Мяса","Meat World"},
    {"suburbs-1","Главная улица","Main Street"},
    {"suburbs-2","Гетто","Ghetto"},
    {"suburbs-3","Район дома","Home"},
    {"suburbs-4","Окраины","Suburbs"},
    {"torabora","Тора-Бора","Tora Bora"},
    {"underhub","Канализационный коллектор","Obligatory Sewer Complex"},
    {"vinceshouse","Дом Винса","Vinces House"},
    {"westmall","Супермаркет","West Mall"},
    {"trainingcamp-part1","Лагерь террористов","Terrorist Training Camp"},
    {"trainingcamp-part2","Лагерь террористов","Terrorist Training Camp"},
    {"trainingcamp-part3","Лагерь террористов","Terrorist Training Camp"},
    {"trainingcamp2","Лагерь террористов","Terrorist Camp Underground"},
    {"trainingcamp3","Лагерь террористов","Terrorist Camp Underground"},
    {"trainingcamp4","Лагерь террористов","Terrorist Training Camp"},
    {"intro","Вступление","Intro"},
    {"pl-bandithideout","Логово бандитов","Bandits Hideout"},
    {"pl-brewery","Завод химикатов","Chemical Factory"},
    {"pl-church","Церковь ВД Клана","Church of the VD Clan"},
    {"pl-colemancave","Шахта Коулмана","ColeMine"},
    {"pl-compound","Ферма целебных трав","Medicinal Herb Farm"},
    {"pl-credits","Титры","Credits"},
    {"pl-eastmall","Супермаркет","Yeeland's FUN LAND"},
    {"pl-endofmonday","Район ж/д станции","Trainyard Area"},
    {"pl-endofthursday","Промзона","Industrial Area"},
    {"pl-estates","Трущобы","Hovels Area"},
    {"pl-finalboss","Финальная битва","The Final Showdown"},
    {"pl-forest","Лагерь выживальщиков","Survivalist Encampment"},
    {"pl-greenbelt1","Район офиса PU Games","PU Games Center"},
    {"pl-greenbelt2","Район Серого Дома","The Wipe House"},
    {"pl-hell_ent","Район Адской Дыры","Hell Hole"},
    {"pl-hell_part1","Адская Дыра","Hell Hole"},
    {"pl-hell_part2","Адская Дыра","Hell Hole"},
    {"pl-highlands","Район ж/д станции","Trainyard Area"},
    {"pl-industry","Район завода химикатов","Chemical Factory Area"},
    {"pl-industry2","Промзона","Industrial Area"},
    {"pl-intro","Вступление Paradise Lost","Paradise Lost Intro"},
    {"pl-junkyard","Свалка","Junkyard"},
    {"pl-junkyardarena-apoc","Арена свалки","Junkyard Arena"},
    {"pl-junkyardarena","Арена свалки","Junkyard Arena"},
    {"pl-meadow","Молочная ферма","Old Man's Milk Farm"},
    {"pl-outro-ac","Покоритель Апокалипсиса","Apocalypse Conqueror"},
    {"pl-outro","Финал","Finale"},
    {"pl-robofact","Завод робототехники","Robotics Factory"},
    {"pl-rwsblock","Офисный комплекс","Old Office Complex"},
    {"pl-saloon","Салун и тюрьма","Jail"},
    {"pl-suburbs-1","Район магазина Хабиба","Habib's Survival Store"},
    {"pl-suburbs-2","Гетто","Ghetto"},
    {"pl-suburbs-3","Район Адской Дыры","Hell Hole"},
    {"pl-suburbs-4","Окраины","Old Suburbs"},
    {"pl-torabora","Тора-Бора","Tora Bora"},
    {"pl-underhub","Канализационный коллектор","Obligatory Sewer Complex"},
    {"pl-westmall","Центр контроля животных","Animal Control Center"},
    {"pl-winterwonderland","Снежная Страна Чудес","Winter Wonderland"},
};
static void slot_title47(char *dst,const char *map,int english){
    if(!strncmp(map,"ngt-",4))map+=4;
    for(size_t i=0;i<sizeof slot_names47/sizeof *slot_names47;i++){
        if(!strcmp(map,slot_names47[i].key)){
            strcpy(dst,english?slot_names47[i].en:slot_names47[i].ru);
            return;
        }
    }
    strcpy(dst,english?"Unknown location":"Неизвестная локация");
}
static long long slot_stat47(const char *path,Slot47 *out){
    SceIoStat st;
    if(sceIoGetstat(path,&st)<0)return -1;
    SceRtcTick utc,local;
    SceDateTime dt;
    if(sceRtcGetTick(&st.st_mtime,&utc)>=0 &&
       sceRtcConvertUtcToLocalTime(&utc,&local)>=0 &&
       sceRtcSetTick(&dt,&local)>=0 && dt.year>=1980 && dt.year<=9999){
        out->modified413=utc.tick;
        snprintf(out->date,sizeof out->date,"%02d.%02d.%04d",dt.day,dt.month,dt.year);
        snprintf(out->time,sizeof out->time,"%02d:%02d",dt.hour,dt.minute);
    }
    return st.st_size;
}
// Optional, read-only day previews for older saves. Match the exact prefix
// (including map, random seed and timer), campaign and length, never a slot
// number alone. This is purely a UI hint and cannot affect the saved world.
#ifndef SLOT_INDEX413_PATH
#define SLOT_INDEX413_PATH "ux0:data/postal2-vita/slotinfo413.bin"
#endif
static void old_preview413(const unsigned char *header,long long size,Slot47 *out){
    static unsigned char index[8+108*32];
    static int n=-1;
    if(n<0){
        n=0;
        FILE *f=fopen(SLOT_INDEX413_PATH,"rb");
        if(f){
            size_t len=fread(index,1,sizeof index,f);
            if(len>=116 && (len-8)%108==0 && !memcmp(index,"P2IDX413",8) &&
               fgetc(f)==EOF && !ferror(f))n=(int)((len-8)/108);
            fclose(f);
        }
    }
    for(int i=0;i<n;i++){
        const unsigned char *p=index+8+i*108;
        uint32_t length;
        memcpy(&length,p,4);
        if(length!=size || p[4]!=out->campaign || p[7] || p[6]>15 ||
           p[5]<1 || p[5]>(out->campaign==1?2:out->campaign==2?7:5) ||
           memcmp(header,p+8,100))continue;
        out->day413=p[5];out->difficulty413=p[6];
        break;
    }
}
// P2RSAVE v3 stores a postcard string first. All shipped map identifiers
// fit in one varint byte. Reject unexpected lengths before indexing.
// This is a label only. Full validation and backup retry belong to read_slot27.
static int slot_header47(const char *path,long long size,int english,Slot47 *out){
    if(size<18 || size>12*1024*1024)return 0;
    FILE *f=fopen(path,"rb");
    if(!f)return 0;
    unsigned char bytes[100];
    size_t read_count=fread(bytes,1,sizeof bytes,f);
    fclose(f);
    if(read_count<14 || memcmp(bytes,"P2RSAVE\0\3\0\0\0",12))return 0;
    unsigned n=bytes[12];
    if(n==0||n>63||13+n>read_count||size<17+n)return 0;
    char map[64];
    for(unsigned i=0;i<n;i++){
        unsigned char c=bytes[13+i];
        if(c>='A'&&c<='Z')c+='a'-'A';
        if(!(c>='a'&&c<='z')&&!(c>='0'&&c<='9')&&c!='-'&&c!='_')return 0;
        map[i]=(char)c;
    }
    map[n]=0;
    // Optional first URL option in v3. Do not decode arbitrary option lists.
    // Unknown or absent metadata never invalidates an older save.
    out->day413=0;out->difficulty413=-1;
    size_t off=13+n;
    if(off+17<=read_count&&bytes[off]>0&&bytes[off]<128&&bytes[off+1]==15&&
       !memcmp(bytes+off+2,"VitaDay413=",11)){
        const unsigned char *p=bytes+off+13;
        int day=p[0]-'0';
        if(day>=1&&day<=(out->campaign==1?2:out->campaign==2?7:5)&&p[1]==':'&&
           p[2]>='0'&&p[2]<='9'&&p[3]>='0'&&p[3]<='9'){
            int diff=10*(p[2]-'0')+p[3]-'0';
            out->day413=day;
            if(diff<16)out->difficulty413=diff;
        }
    }
    if(!out->day413 && read_count==sizeof bytes)old_preview413(bytes,size,out);
    slot_title47(out->location,map,english);
    return 1;
}
// 0 empty, 1 readable header, -1 file present but no readable header.
static int slot_read47(int campaign,int slot,int english,Slot47 *out){
    memset(out,0,sizeof *out);
    out->campaign=campaign;
    if((unsigned)campaign>3||slot<1||slot>4)return 0;
    int result=0;
    for(int backup=0;backup<=1;backup++){
        char path[192];
        if((unsigned)snprintf(path,sizeof path,"%s/dev29-%d-%d.%s",game_path341(),campaign,slot,backup?"bak":"sav")>=sizeof path)return -1;
        Slot47 item={.campaign=campaign,.backup=backup};
        long long size=slot_stat47(path,&item);
        if(size<0)continue;
        if(slot_header47(path,size,english,&item)){*out=item;return 1;}
        result=-1;
    }
    return result;
}
#endif
#endif

