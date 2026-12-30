#ifndef POSTAL_BOOT_51
#define POSTAL_BOOT_51
int boot_version51(void);
int installed52(int campaign);
int addon79e(int campaign);
int boot_available51(int campaign);
const char *boot_error51(void);
const char *boot_detail51(int campaign);
int boot_scan51(const char *root);
const char *boot_report51(void);
int boot_start51(void);
#ifdef BOOT_IMPLEMENTATION51
#include <stdio.h>
#include <string.h>
#include <stdint.h>
typedef struct {const char *path; long bytes; unsigned group,mask;} Asset51;
static const Asset51 assets51[]={
#include "catalog-5.1.inc"
};
static struct {
    int version,ok[4],installed[4],partial[4];
    unsigned files,hot,bytes;
    char why[4][160],report[192];
} boot51;
int addon79e(int i){
    if(i!=1&&i!=3)return 0;
    return boot51.installed[i]?boot51.installed[i]:-boot51.partial[i];
}
int installed52(int i){return (unsigned)i<4?boot51.installed[i]:0;}
int boot_version51(void){return boot51.version;}
int boot_available51(int i){return (unsigned)i<4 && boot51.ok[i];}
const char *boot_error51(void){return boot51.why[0];}
const char *boot_detail51(int i){return (unsigned)i<4?boot51.why[i]:"Invalid campaign";}
const char *boot_report51(void){
    snprintf(boot51.report,sizeof boot51.report,
        "BOOT51 version=%d base=%d AW=%d AWP=%d PL=%d checked=%u warm_files=%u warm_bytes=%u",
        boot51.version,boot51.ok[0],boot51.ok[1],boot51.ok[2],boot51.ok[3],
        boot51.files,boot51.hot,boot51.bytes);
    return boot51.report;
}
static long inspect51(const char *root,const char *rel,int warm){
    char path[512];
    if((unsigned)snprintf(path,sizeof path,"%s/%s",root,rel)>=sizeof path)return -1;
    FILE *f=fopen(path,"rb");
    if(!f)return -1;
    long len=fseek(f,0,SEEK_END)?-1:ftell(f);
    unsigned char head[64];
    if(len<4||fseek(f,0,SEEK_SET)||fread(head,1,4,f)!=4)len=-1;
    else {
        const char *ext=strrchr(rel,'.');
        if(ext&&(ext[1]=='u'||!strcmp(ext,".fuk"))&&memcmp(head,"\xc1\x83\x2a\x9e",4))len=-1;
        if(ext&&!strcmp(ext,".ogg")&&memcmp(head,"OggS",4))len=-1;
    }
    if(len>0&&warm){
        /* Bounded sequential read into the filesystem cache, no permanent heap. */
        static unsigned char page[8192];
        long end=len<65536?len:65536, off=4;
        while(off<end){
            size_t n=(size_t)(end-off);
            if(n>sizeof page)n=sizeof page;
            if(fread(page,1,n,f)!=n){len=-1;break;}
            off+=(long)n;
        }
        if(len>0){boot51.bytes+=(unsigned)off;boot51.hot++;}
    }
    fclose(f);boot51.files++;
    return len;
}
// Read each directory once. Full package validation stays in the UE2 loaders.
// Check headers immediately for configuration, the core packages and entry maps.
#ifdef __vita__
#include <psp2/io/dirent.h>
#include <strings.h>
#define ASSETS512 (sizeof assets51/sizeof *assets51)
static long sizes512[ASSETS512];
static void scan512(const char *root){
    memset(sizes512,0,sizeof sizes512);
    for(unsigned i=0;i<ASSETS512;i++){
        const char *path=assets51[i].path,*slash=strrchr(path,'/');
        if(!slash||sizes512[i])continue;
        size_t len=slash-path+1;
        char dir[512];
        if((unsigned)snprintf(dir,sizeof dir,"%s/%.*s",root,(int)len-1,path)>=sizeof dir)continue;
        SceUID fd=sceIoDopen(dir);
        for(unsigned j=i;j<ASSETS512;j++){
            const char *s=assets51[j].path;
            if(!strncasecmp(path,s,len)&&!strchr(s+len,'/'))sizes512[j]=-1;
        }
        if(fd<0)continue;
        SceIoDirent e;
        memset(&e,0,sizeof e);
        while(sceIoDread(fd,&e)>0){
            if(e.d_stat.st_size>=4&&e.d_stat.st_size<=0x7fffffff){
                for(unsigned j=i;j<ASSETS512;j++){
                    const char *s=assets51[j].path;
                    if(!strncasecmp(path,s,len)&&!strcasecmp(s+len,e.d_name))sizes512[j]=(long)e.d_stat.st_size;
                }
            }
            memset(&e,0,sizeof e);
        }
        sceIoDclose(fd);
    }
}
#else
static void scan512(const char *root){(void)root;}
#endif
static long size512(const char *root,unsigned i,int hot){
#ifdef __vita__
    if(!hot && sizes512[i]>0){boot51.files++;return sizes512[i];}
#endif
    return inspect51(root,assets51[i].path,hot);
}

static int localized513(const Asset51 *a,long len){
    static const struct {const char *name;unsigned bytes;} xp74[]={
    {"Animations/FP_Weapons_AW.ukx",1441003u},
    {"Animations/FP_Weapons_ED.ukx",5192496u},
    {"Animations/MoreCharacters.ukx",1587040u},
    {"Animations/MoreHeads.ukx",450946u},
    {"Maps/Church.fuk",8517044u},
    {"Maps/Credits.fuk",358467u},
    {"Maps/Greenbelt1.fuk",10898317u},
    {"Maps/Highlands.fuk",8068776u},
    {"Maps/Hospital.fuk",20928458u},
    {"Maps/LowerParadise2.fuk",7792442u},
    {"Maps/rwsblock.fuk",8268966u},
    {"Maps/suburbs-2.fuk",11096849u},
    {"Paradise Lost/Maps/Hospital.fuk",20929516u},
    {"Paradise Lost/Maps/PL-Credits.fuk",380163u},
    {"Paradise Lost/Maps/PL-Industry.fuk",9837172u},
    {"Paradise Lost/System/PLBase.u",46188u},
    {"Paradise Lost/System/PLFX.u",177227u},
    {"Paradise Lost/System/PLGame.u",441102u},
    {"Paradise Lost/System/PLInventory.u",296798u},
    {"Paradise Lost/System/PLPawns.u",1581865u},
    {"Paradise Lost/System/PLShell.u",174058u},
    {"Paradise Lost/System/RevSkr01.u",23673u},
    {"Paradise Lost/System/RevSkr02.u",17528u},
    {"Paradise Lost/System/xPatch.ini",1383u},
    {"StaticMeshes/xGoreMesh.usx",3822882u},
    {"System/AIPack.u",1456093u},
    {"System/AWEffects.u",75981u},
    {"System/AWGame.u",574u},
    {"System/AWInventory.u",288773u},
    {"System/AWPStuff.u",290612u},
    {"System/AWPStuffToo.u",31198u},
    {"System/AWPawns.u",706882u},
    {"System/AWShell.u",35073u},
    {"System/AWWrapGame.u",580u},
    {"System/BaseFX.u",144028u},
    {"System/BasePeople.u",1839212u},
    {"System/Core.u",69714u},
    {"System/Default.ini",14803u},
    {"System/EDStuff.u",269706u},
    {"System/Editor.u",587355u},
    {"System/Engine.u",5068370u},
    {"System/FPSGame.u",529954u},
    {"System/FX.u",681986u},
    {"System/FX2.u",41052u},
    {"System/Fire.u",15763u},
    {"System/GameTypes.u",695530u},
    {"System/Inventory.u",1139889u},
    {"System/IpDrv.u",55069u},
    {"System/MoreGame.u",407146u},
    {"System/MultiBase.u",563553u},
    {"System/MultiGame.u",251910u},
    {"System/MultiStuff.u",85069u},
    {"System/P2R.u",34351u},
    {"System/People.u",286397u},
    {"System/Postal2Extras.u",274280u},
    {"System/Postal2Game.u",3945211u},
    {"System/Postal2Holidays.u",428094u},
    {"System/PostalArcade.u",152815u},
    {"System/ReopeningJune2016Scr.u",6895u},
    {"System/Shell.u",1511236u},
    {"System/UBrowser.u",365306u},
    {"System/UDebugMenu.u",228133u},
    {"System/UTBrowser.u",224419u},
    {"System/UTServerAdmin.u",122192u},
    {"System/UWeb.u",32042u},
    {"System/UWindow.u",727252u},
    {"System/UnrealEd.u",8407u},
    {"System/xPatch.ini",1383u},
    {"Textures/P2Credits_Tex.utx",25431106u},
    {"Textures/p2fonts.utx",31282640u},
    {"Textures/xBloodAndGore.utx",2374162u},
    {"Textures/xPatchExtraTex.utx",8697505u},
    {"Textures/xVendingTex.utx",5417387u},
    };
    if((a->mask&32u)&&len>0)for(unsigned j=0;j<sizeof xp74/sizeof *xp74;j++)
        if(xp74[j].bytes==(unsigned)len&&!strcasecmp(a->path,xp74[j].name))return 1;
    static const struct {const char *name;unsigned en,ru;} translated[]={
    {"Sounds/AW7Sounds.uax",3100152,3106470},
    {"Sounds/AWDialog.uax",76362684,84143460},
    {"Sounds/AW_OutroSoundtrack.uax",4424014,4423944},
    {"Sounds/AW_PigeonsSoundtrack.uax",7763767,7763740},
    {"Sounds/BFemaleDialog.uax",67982282,26660703},
    {"Sounds/BMaleDialog.uax",106210266,133509598},
    {"Sounds/DudeDialog.uax",50438071,62076001},
    {"Sounds/EasterSounds.uax",8173572,4058620},
    {"Sounds/FanaticDialog.uax",33023942,49805819},
    {"Sounds/GMaleDialog.uax",29780318,34456681},
    {"Sounds/GaryDialog.uax",4875428,5764098},
    {"Sounds/HabibDialog.uax",2607600,4833782},
    {"Sounds/KrotchyDialog.uax",900114,1471046},
    {"Sounds/MFemaleDialog.uax",128233070,42678592},
    {"Sounds/MMaleDialog.uax",82647132,89702230},
    {"Sounds/MikeJDialog.uax",25633558,13758561},
    {"Sounds/Movies.uax",19083026,14671399},
    {"Sounds/Protestors.uax",944005,1239643},
    {"Sounds/RedneckDialog.uax",2514759,2614625},
    {"Sounds/ReopeningJune2016SO.uax",4625292,4804288},
    {"Sounds/StPatricksDaySounds.uax",2421881,2412557},
    {"Sounds/VendacureDialog.uax",808550,723502},
    {"Sounds/VinceDialog.uax",1222717,2186361},
    {"Sounds/VinceDialog2.uax",15696520,8368395},
    {"Sounds/WFemaleAltDialog.uax",85644326,32532853},
    {"Sounds/WFemaleDialog.uax",33887914,38771211},
    {"Sounds/WMaleAltDialog.uax",98492745,123883962},
    {"Sounds/WMaleDialog.uax",42143166,55441703},
    {"Sounds/WifeDialog.uax",564441,611771},
    {"Maps/Bridge.fuk",4296373,4296335},
    {"Maps/Gayfish.fuk",9120210,9123471},
    {"Maps/WestMall.fuk",6961420,6962250},
    {"System/Engine.int",14023,62},
    {"System/GameTypes.int",13375,29162},
    {"System/Postal2Splash.bmp",197688,786488},
    {"System/Subtitles.ini",4101106,5687338},
    {"Textures/AW7Tex.utx",23324298,26471039},
    {"Textures/AW7_EDZombies.utx",40493059,40493067},
    {"Textures/AW_Characters.utx",34799374,34799362},
    {"Textures/AW_Local.utx",5428095,5427035},
    {"Textures/AW_ProductName.utx",524769,524773},
    {"Textures/AW_Textures.utx",9990281,9990323},
    {"Textures/BoltonSkins.utx",752555,752534},
    {"Textures/Boltons_Tex.utx",12260955,12260958},
    {"Textures/ChameleonSkins.utx",45240957,45240849},
    {"Textures/ChameleonSkins2.utx",8482942,8482949},
    {"Textures/ClassicIcons.utx",1178248,1178252},
    {"Textures/ED_WeaponSkins.utx",10564653,10564649},
    {"Textures/EasterTextures.utx",1748699,1748701},
    {"Textures/HUDpack.utx",4151061,4129066},
    {"Textures/Halloweeen_Tex.utx",24882547,24882528},
    {"Textures/Introbox_textures.utx",3782454,3782457},
    {"Textures/JW_textures.utx",13547497,13547503},
    {"Textures/JakeWS.utx",3216257,3216254},
    {"Textures/Josh-textures.utx",42503784,42503385},
    {"Textures/MRT_Easter.utx",11368869,11368873},
    {"Textures/P2ETextures.utx",5178222,5178226},
    {"Textures/P2Misc-Halloween.utx",11939035,14456089},
    {"Textures/P2Misc.utx",13844330,13843962},
    {"Textures/P2Misc_Full.utx",16343300,16386980},
    {"Textures/P2R_Tex_D.utx",16839334,17560105},
    {"Textures/ReopeningJune2016TEX.utx",15943525,15943530},
    {"Textures/STV-3.utx",18963945,18963850},
    {"Textures/STV2.utx",17538513,17538337},
    {"Textures/Startup_HiRes.utx",1575513,1575520},
    {"Textures/StuffSkins.utx",6340287,6340180},
    {"Textures/Timb.utx",36907747,36906504},
    {"Textures/Vend_ATF.utx",2624378,2624382},
    {"Textures/WeaponSkins.utx",9402967,9402923},
    {"Textures/WeaponSkins_Bloody.utx",1837936,1837940},
    {"Textures/Zo_Base.utx",15444037,15444038},
    {"Textures/Zo_Cmpd.utx",22336997,22335884},
    {"Textures/Zo_Greenbelt.utx",32263957,32261813},
    {"Textures/Zo_Highlands.utx",11885871,11885720},
    {"Textures/Zo_Industrial.utx",39194525,39194363},
    {"Textures/Zo_Napalm.utx",5759774,5759715},
    {"Textures/Zo_PoundTex.utx",2924637,2924640},
    {"Textures/Zo_Tora_Height.utx",10266079,10266081},
    {"Textures/ben_skins.utx",6097290,6097203},
    {"Textures/buyscreen.utx",524826,524812},
    {"Textures/dj-proto.utx",2154764,2154747},
    {"Textures/hospital-sw.utx",8740535,8740537},
    {"Textures/mex_pack1.utx",24295385,24295381},
    {"Textures/nathans.utx",4052338,3986270},
    {"Textures/slaughterhouse-sw.utx",19364423,19364398},
    {"Textures/spew.utx",6875694,6875356},
    {"Textures/xPatchTex.utx",9530721,10951309},
    {"Textures/xVendingTex.utx",4892980,5417387},
    {"Paradise Lost/Sounds/BritMaleDialog.uax",33657737,16365243},
    {"Paradise Lost/Sounds/DialogJohn.uax",1787586,1437746},
    {"Paradise Lost/Sounds/PL-Dialog.uax",174449036,192458931},
    {"Paradise Lost/Sounds/PL-Dialog2.uax",124623604,129249202},
    {"Paradise Lost/Sounds/PL-Dialog3.uax",5745603,2100775},
    {"Paradise Lost/Sounds/PL-LevelSounds.uax",8962327,9017511},
    {"Paradise Lost/Sounds/PL-TylerWAV.uax",19912647,19915263},
    {"Paradise Lost/Sounds/PLDialogSurvivalist.uax",84377633,141945199},
    {"Paradise Lost/Sounds/PisstrapDialog.uax",11458054,14150701},
    {"Paradise Lost/Sounds/RevGCCSO.uax",5408869,5358095},
    {"Paradise Lost/Sounds/WMaleLawmenDialog.uax",40257603,51396879},
    {"Paradise Lost/Maps/PL-Church.fuk",11119224,11124363},
    {"Paradise Lost/Maps/PL-ColemanCave.fuk",7124155,7125394},
    {"Paradise Lost/Maps/PL-Compound.fuk",10036663,10037736},
    {"Paradise Lost/Maps/PL-FinalBoss.fuk",12423183,12423856},
    {"Paradise Lost/Maps/PL-Hell_Part2.fuk",14978894,14979801},
    {"Paradise Lost/Maps/PL-Highlands.fuk",10109007,10108514},
    {"Paradise Lost/Maps/PL-JunkyardArena-Apoc.fuk",4127734,4127971},
    {"Paradise Lost/Maps/PL-JunkyardArena.fuk",4576644,4577071},
    {"Paradise Lost/Maps/PL-ToraBora.fuk",5891504,5890047},
    {"Paradise Lost/Maps/PL-WinterWonderLand.fuk",17136399,17136675},
    {"Paradise Lost/Maps/PL-suburbs-3.fuk",17156407,17159506},
    {"Paradise Lost/Music/LarryTheKrab-1YouseGotIt.ogg",18822,29545},
    {"Paradise Lost/Music/LarryTheKrab-2ImTheSidekick.ogg",103418,193160},
    {"Paradise Lost/System/AWGame.int",726,586},
    {"Paradise Lost/System/AWInventory.int",819,2126},
    {"Paradise Lost/System/AWPStuff.int",1675,3904},
    {"Paradise Lost/System/AWShell.int",1100,2308},
    {"Paradise Lost/System/Brewery.int",261,532},
    {"Paradise Lost/System/Bridge.int",72,118},
    {"Paradise Lost/System/Church.int",226,450},
    {"Paradise Lost/System/Compound.int",66,134},
    {"Paradise Lost/System/CowPasture.int",72,166},
    {"Paradise Lost/System/DogPound.int",68,154},
    {"Paradise Lost/System/EDStuff.int",1374,3832},
    {"Paradise Lost/System/EastMall.int",110,746},
    {"Paradise Lost/System/ElephantPreserve.int",169,338},
    {"Paradise Lost/System/Engine.int",14023,62},
    {"Paradise Lost/System/Estates.int",92,170},
    {"Paradise Lost/System/Forest.int",62,114},
    {"Paradise Lost/System/GameTypes.int",3886,29162},
    {"Paradise Lost/System/Gayfish.int",315,604},
    {"Paradise Lost/System/Gayfish2.int",315,604},
    {"Paradise Lost/System/Greenbelt1.int",102,186},
    {"Paradise Lost/System/Greenbelt2.int",96,182},
    {"Paradise Lost/System/Highlands.int",78,170},
    {"Paradise Lost/System/Hospital.int",201,378},
    {"Paradise Lost/System/Industry.int",72,154},
    {"Paradise Lost/System/Industry2.int",80,134},
    {"Paradise Lost/System/Inventory.int",10151,28060},
    {"Paradise Lost/System/Junkyard.int",380,754},
    {"Paradise Lost/System/Library1.int",163,336},
    {"Paradise Lost/System/Library2.int",80,174},
    {"Paradise Lost/System/LowerParadise.int",78,178},
    {"Paradise Lost/System/LowerParadise2.int",78,178},
    {"Paradise Lost/System/MilitaryBase.int",94,150},
    {"Paradise Lost/System/MilitaryBase2.int",171,324},
    {"Paradise Lost/System/MilitaryBase3.int",168,170},
    {"Paradise Lost/System/MilitaryBase4.int",173,324},
    {"Paradise Lost/System/Napalm.int",181,324},
    {"Paradise Lost/System/P2R.int",138,214},
    {"Paradise Lost/System/PLGame.int",3188,22998},
    {"Paradise Lost/System/PLInventory.int",3589,10362},
    {"Paradise Lost/System/PLPawns.int",944,3386},
    {"Paradise Lost/System/PLShell.int",6708,23726},
    {"Paradise Lost/System/Parade.int",90,182},
    {"Paradise Lost/System/ParcelCenter.int",74,122},
    {"Paradise Lost/System/Police.int",236,398},
    {"Paradise Lost/System/Postal2Extras.int",784,6358},
    {"Paradise Lost/System/Postal2Game.int",8671,23230},
    {"Paradise Lost/System/Postal2Holidays.int",154,802},
    {"Paradise Lost/System/PostalArcade.int",1116,726},
    {"Paradise Lost/System/RWSBlock.int",78,166},
    {"Paradise Lost/System/Shell.int",36240,129064},
    {"Paradise Lost/System/Slaughterhouse.int",70,134},
    {"Paradise Lost/System/Subtitles.ini",5118662,7101844},
    {"Paradise Lost/System/ToraBora.int",103,208},
    {"Paradise Lost/System/TrainingCamp-part1.int",96,174},
    {"Paradise Lost/System/TrainingCamp-part2.int",131,244},
    {"Paradise Lost/System/TrainingCamp-part3.int",656,1294},
    {"Paradise Lost/System/TrainingCamp2.int",102,174},
    {"Paradise Lost/System/TrainingCamp3.int",102,174},
    {"Paradise Lost/System/TrainingCamp4.int",201,174},
    {"Paradise Lost/System/UTBrowser.int",7988,96},
    {"Paradise Lost/System/UWindow.int",263,522},
    {"Paradise Lost/System/Underhub.int",1041,2088},
    {"Paradise Lost/System/VincesHouse.int",899,1184},
    {"Paradise Lost/System/WestMall.int",110,230},
    {"Paradise Lost/System/easterarena.int",92,194},
    {"Paradise Lost/System/lowerparadise3.int",112,178},
    {"Paradise Lost/System/ngt-brewery.int",261,532},
    {"Paradise Lost/System/ngt-church.int",226,450},
    {"Paradise Lost/System/ngt-compound.int",66,134},
    {"Paradise Lost/System/ngt-easterarena.int",92,194},
    {"Paradise Lost/System/ngt-eastmall.int",110,746},
    {"Paradise Lost/System/ngt-estates.int",92,170},
    {"Paradise Lost/System/ngt-forest.int",62,114},
    {"Paradise Lost/System/ngt-greenbelt1.int",102,186},
    {"Paradise Lost/System/ngt-greenbelt2.int",96,182},
    {"Paradise Lost/System/ngt-highlands.int",78,170},
    {"Paradise Lost/System/ngt-industry.int",72,154},
    {"Paradise Lost/System/ngt-industry2.int",80,134},
    {"Paradise Lost/System/ngt-junkyard.int",380,754},
    {"Paradise Lost/System/ngt-library1.int",163,336},
    {"Paradise Lost/System/ngt-library2.int",80,174},
    {"Paradise Lost/System/ngt-napalm.int",181,324},
    {"Paradise Lost/System/ngt-parade.int",90,182},
    {"Paradise Lost/System/ngt-parcelcenter.int",74,122},
    {"Paradise Lost/System/ngt-police.int",236,398},
    {"Paradise Lost/System/ngt-rwsblock.int",78,166},
    {"Paradise Lost/System/ngt-slaughterhouse.int",70,134},
    {"Paradise Lost/System/ngt-suburbs-1.int",186,222},
    {"Paradise Lost/System/ngt-suburbs-2.int",421,830},
    {"Paradise Lost/System/ngt-suburbs-3.int",2926,6760},
    {"Paradise Lost/System/ngt-suburbs-4.int",64,130},
    {"Paradise Lost/System/ngt-torabora.int",103,208},
    {"Paradise Lost/System/ngt-underhub.int",1041,2088},
    {"Paradise Lost/System/ngt-westmall.int",110,230},
    {"Paradise Lost/System/pl-bandithideout.int",74,162},
    {"Paradise Lost/System/pl-brewery.int",82,162},
    {"Paradise Lost/System/pl-church.int",92,166},
    {"Paradise Lost/System/pl-colemancave.int",66,158},
    {"Paradise Lost/System/pl-compound.int",88,178},
    {"Paradise Lost/System/pl-eastmall.int",1356,2708},
    {"Paradise Lost/System/pl-estates.int",72,130},
    {"Paradise Lost/System/pl-finalboss.int",128,246},
    {"Paradise Lost/System/pl-forest.int",128,250},
    {"Paradise Lost/System/pl-greenbelt1.int",308,664},
    {"Paradise Lost/System/pl-greenbelt2.int",329,646},
    {"Paradise Lost/System/pl-hell_ent.int",154,342},
    {"Paradise Lost/System/pl-hell_part1.int",34,146},
    {"Paradise Lost/System/pl-hell_part2.int",76,230},
    {"Paradise Lost/System/pl-highlands.int",902,1852},
    {"Paradise Lost/System/pl-industry.int",206,432},
    {"Paradise Lost/System/pl-industry2.int",80,134},
    {"Paradise Lost/System/pl-junkyard.int",380,754},
    {"Paradise Lost/System/pl-junkyardarena-apoc.int",427,848},
    {"Paradise Lost/System/pl-junkyardarena.int",427,848},
    {"Paradise Lost/System/pl-meadow.int",34,158},
    {"Paradise Lost/System/pl-robofact.int",455,1120},
    {"Paradise Lost/System/pl-rwsblock.int",511,1016},
    {"Paradise Lost/System/pl-saloon.int",58,158},
    {"Paradise Lost/System/pl-suburbs-1.int",242,482},
    {"Paradise Lost/System/pl-suburbs-2.int",337,672},
    {"Paradise Lost/System/pl-suburbs-3.int",142,318},
    {"Paradise Lost/System/pl-suburbs-4.int",72,130},
    {"Paradise Lost/System/pl-torabora.int",195,392},
    {"Paradise Lost/System/pl-underhub.int",939,1884},
    {"Paradise Lost/System/pl-westmall.int",305,620},
    {"Paradise Lost/System/pl-winterwonderland.int",84,182},
    {"Paradise Lost/System/suburbs-1.int",186,222},
    {"Paradise Lost/System/suburbs-2.int",423,830},
    {"Paradise Lost/System/suburbs-3.int",2930,6760},
    {"Paradise Lost/System/suburbs-4.int",64,130},
    {"Paradise Lost/Textures/Desert.utx",25652723,25652720},
    {"Paradise Lost/Textures/MrD_PL_Tex.utx",93477537,93477519},
    {"Paradise Lost/Textures/P2InteriorTex.utx",34624779,34624770},
    {"Paradise Lost/Textures/PL-Brewery_T.utx",7880465,7880470},
    {"Paradise Lost/Textures/PL-IntroTex.utx",45796049,45796053},
    {"Paradise Lost/Textures/PL-KamekTex.utx",1104638,1104640},
    {"Paradise Lost/Textures/PL-MarketSigns.utx",15385640,15385645},
    {"Paradise Lost/Textures/PL-MarphyTex.utx",11509739,11509752},
    {"Paradise Lost/Textures/PL-MarphyTex2.utx",219258,219263},
    {"Paradise Lost/Textures/PL-Meadow_T.utx",4090789,4090786},
    {"Paradise Lost/Textures/PL-MeshSkins.utx",18924058,18924061},
    {"Paradise Lost/Textures/PL-MiscMeshTex.utx",3411158,3411161},
    {"Paradise Lost/Textures/PL-NuclearWinter.utx",10914084,10914087},
    {"Paradise Lost/Textures/PL-RainyFoliage.utx",122719070,122719078},
    {"Paradise Lost/Textures/PLBystanderSkins.utx",50211932,50211936},
    {"Paradise Lost/Textures/PLCharacterSkins.utx",52080454,52080456},
    {"Paradise Lost/Textures/PLHud.utx",22395287,21487847},
    {"Paradise Lost/Textures/PLVendingMenuTextures.utx",3082498,3082503},
    {"Paradise Lost/Textures/PL_Craptrap.utx",3671600,3671605},
    {"Paradise Lost/Textures/PL_DaC.utx",28074943,28074947},
    {"Paradise Lost/Textures/PL_Hart2.utx",61315038,61315034},
    {"Paradise Lost/Textures/PL_Product.utx",262522,262526},
    {"Paradise Lost/Textures/PL_Wester.utx",15822634,15822639},
    {"Paradise Lost/Textures/PL_hart.utx",150556157,150556162},
    {"Paradise Lost/Textures/ProjectorTextures.utx",6337123,6337119},
    {"Paradise Lost/Textures/Zo_Cmpd.utx",21812655,21811541},
    };
    if(!(a->mask&32)||len<=0)return 0;
    for(unsigned i=0;i<sizeof translated/sizeof *translated;i++)
        if(translated[i].en==a->bytes&&translated[i].ru==(unsigned)len&&!strcasecmp(translated[i].name,a->path))return 1;
    return 0;
}
static unsigned group51(const char *root,unsigned mask,unsigned group){
    const char *last=NULL;
    long len=0;
    for(unsigned i=0;i<sizeof assets51/sizeof *assets51;i++){
        const Asset51 *a=assets51+i;
        if(a->group!=group||!(mask&a->mask))continue;
        if(!last||strcmp(last,a->path)){
            last=a->path;
            len=size512(root,i,!group&&(!strcmp(last,"System/Core.u")||
                 !strcmp(last,"System/Engine.u")||!strcmp(last,"Animations/Characters.ukx")||
                 !strcmp(last,"Maps/intro.fuk")||!strcmp(last,"Maps/suburbs-3.fuk")));
        }
        if(len!=a->bytes && (mask&32u) && (a->mask&32u) && len>=64){
            const char *ext=strrchr(last,'.');
            if(ext&&!strcasecmp(ext,".utx")&&inspect51(root,last,0)==len){mask&=~(a->mask&~32u);continue;}
        }
        if(len!=a->bytes)mask&=~(localized513(a,len)?(a->mask&~32u):a->mask);
        if(!mask){
            snprintf(boot51.why[group],160,"%s: %s",last,len<0?"missing or invalid header":"unexpected size");
            return 0;
        }
    }
    return mask;
}
static int config51(const char *root,int group){
    const char *files[]={"System/Default.ini","System/DefUser.ini","Paradise Lost/System/Default.ini","Paradise Lost/System/DefUser.ini"};
    for(int i=group?2:0;i<(group?4:2);i++)if(inspect51(root,files[i],0)<0){
        snprintf(boot51.why[group],160,"%s missing or empty",files[i]);return 0;
    }
    return 1;
}
int boot_scan51(const char *root){
    memset(&boot51,0,sizeof boot51);
    long len=root?inspect51(root,"System/Postal2Game.u",1):-1;
    unsigned mask=(len==3945211 && inspect51(root,"System/Engine.u",0)==5068370)?32:0;
    for(unsigned i=0;i<sizeof assets51/sizeof *assets51;i++)
        if(assets51[i].bytes==len&&!strcmp(assets51[i].path,"System/Postal2Game.u"))mask=assets51[i].mask;
    if(!mask){strcpy(boot51.why[0],"System/Postal2Game.u missing, invalid or unknown build");return 0;}
    boot51.version=mask&3?1000:mask&12?1337:mask&16?5025:5100;
    scan512(root);
    if(!config51(root,0)||!group51(root,mask,0))return 0;
    boot51.ok[0]=1;
    boot51.installed[0]=boot51.version;
    {
        // Narrow each add-on catalog independently. Shared files alone cannot identify a build.
        for(int i=1;i<=3;i+=2){
            unsigned found=(i==1||config51(root,3))?group51(root,48,i):0;
            const char *entry=i==1?"System/AWGame.u":"Paradise Lost/System/PLGame.u";
            if(found && inspect51(root,entry,0)<0)found=0;
            boot51.installed[i]=found==16?5025:found==32?5100:0;
            if(!boot51.installed[i]){
#ifdef __vita__
                for(unsigned j=0;j<ASSETS512;j++){
                    if(assets51[j].group==(unsigned)i && sizes512[j]>0){
                        boot51.partial[i]=1;break;
                    }
                }
#else
                boot51.partial[i]=inspect51(root,entry,0)>0;
#endif
            }
            boot51.ok[i]=boot51.installed[i] && (found&mask)!=0;
            if(boot51.installed[i]&&!boot51.ok[i])snprintf(boot51.why[i],160,"version mismatch: v%d",boot51.installed[i]);
        }
        boot51.ok[2]=boot51.ok[1];
    }
    return 1;
}
#endif
#endif
