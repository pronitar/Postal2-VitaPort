using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
using System.IO;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Text;
using System.Collections.Generic;

// The device, controls and touch panel are from help-3.4.cs.
 // Only the port's own artwork and key captions are emitted here.
 // Engine renders the localized background, icons, headings and buttons.
class Guide75B {
    static bool en;
    static Graphics g;
    static Color white=C(0xfff8ec), gold=C(0xe4ae43), amber=C(0xffce44), green=C(0x99de72),
        cyan=C(0x76d9fa), blue=C(0x8dbbff), orange=C(0xff8953), ink=C(0x100807);
    static Color C(int rgb){return Color.FromArgb(unchecked((int)0xff000000)|rgb);}
    static string T(string ru,string us){return en?us:ru;}
    static void Label(string str,float x,float y,float max,float size,Color color,int align=0,bool title=false){
        using(var path=new GraphicsPath())
        using(var family=new FontFamily("Arial"))
        using(var style=new StringFormat(StringFormat.GenericTypographic)){
            path.AddString(str,family,(int)FontStyle.Bold,32,new PointF(0,0),style);
            RectangleF m=path.GetBounds();float scale=size/m.Height;
            float w=Math.Min(max,m.Width*scale*.86f); float left=x-align*w/2;
            using(var mat=new Matrix(w/m.Width,0,0,scale,left-m.Left*w/m.Width,y-m.Top*scale))path.Transform(mat);
            using(var pen=new Pen(Color.FromArgb(224,10,5,3),2.3f)){pen.LineJoin=LineJoin.Round;g.DrawPath(pen,path);}
            using(var fill=new SolidBrush(color))g.FillPath(fill,path);
        }
    }
    static void Stroke(Color c,float w,params float[] xy){
        var points=new PointF[xy.Length/2];for(int i=0;i<points.Length;i++)points[i]=new PointF(xy[2*i],xy[2*i+1]);
        using(var p=new Pen(c,w)){p.StartCap=p.EndCap=LineCap.Round;p.LineJoin=LineJoin.Round;g.DrawLines(p,points);}
    }
    static void Wire(params float[] xy){Stroke(Color.FromArgb(217,12,5,2),3.7f,xy);Stroke(gold,1.32f,xy);}
    static GraphicsPath Round(float x,float y,float w,float h,float r){
        var p=new GraphicsPath();float a=2*r;
        p.AddArc(x,y,a,a,180,90);p.AddArc(x+w-a,y,a,a,270,90);p.AddArc(x+w-a,y+h-a,a,a,0,90);p.AddArc(x,y+h-a,a,a,90,90);p.CloseFigure();return p;
    }
    static void Box(float x,float y,float w,float h,float r,int a,int b,float angle=90){
        using(var p=Round(x,y,w,h,r))using(var br=new LinearGradientBrush(new RectangleF(x-1,y-1,w+2,h+2),C(a),C(b),angle))g.FillPath(br,p);
    }
    static void Disk(float x,float y,float r,int a,int b){
        using(var f=new LinearGradientBrush(new RectangleF(x-r-1,y-r-1,2*r+2,2*r+2),C(a),C(b),67))g.FillEllipse(f,x-r,y-r,2*r,2*r);
    }
    static void Analog(float x,float y){
        Disk(x,y+1,19,0x030403,0x686867);Disk(x,y,18,0x11151b,0x000102);
        Disk(x,y,14,0xb0b1ad,0x1b1b1b);Disk(x,y,13,0x161717,0x030406);
        Disk(x,y-1,11.8f,0x616163,0x131314);
        for(int i=0;i<40;i++){double a=i*.15708;Disk(x+(float)Math.Cos(a)*10,y-1+(float)Math.Sin(a)*10,.44f,0x171719,0x1c1916);}
    }
    static void Symbol(int index,float x,float y,float s,Color c){
        if(index==0)Stroke(c,1.45f,x-s,y+s*.75f,x,y-s,x+s,y+s*.75f,x-s,y+s*.75f);
        if(index==1)using(var pen=new Pen(c,1.45f))g.DrawEllipse(pen,x-s,y-s,2*s,2*s);
        if(index==2)Stroke(c,1.5f,x-s,y-s,x+s,y-s,x+s,y+s,x-s,y+s,x-s,y-s);
        if(index==3){Stroke(c,1.55f,x-s,y-s,x+s,y+s);Stroke(c,1.55f,x-s,y+s,x+s,y-s);}
    }
    static void Button(int id,int x,int y,int c,int dark){
        Disk(x,y,10,0x010000,0x666560);Disk(x,y,9,0x080506,0x191714);
        Disk(x,y-.6f,8.2f,c,dark);Symbol(id,x,y,4.2f,white);
        Stroke(Color.FromArgb(150,255,255,255),.8f,x-3,y-7,x+2,y-7);
    }
    static void Vita(){
        for(int i=0;i<2;i++){
            int x=i==0?207:472;
            Box(x,123,54,30,11,0xf3f0e2,0x44484a);Box(x+2,125,50,24,9,0x8c9195,0x272529);
        }
        Box(185,135,366,177,73,0x110703,0x040202);
        Box(185,129,366,177,73,0xc0beba,0x5e5e5d,69);
        Box(187,131,362,173,71,0x454746,0x030403,59);
        Box(190,134,356,166,68,0x07080b,0x26272b,49);
        Box(193,137,350,160,63,0x343338,0x0b0c0f,75);
        Box(260,136,216,159,12,0x0d0e13,0x050506);
        Box(264,151,208,120,2,0x787777,0x313336);
        Box(265,152,206,118,1,0x13181e,0x050303,80);
        using(var gloss=new SolidBrush(Color.FromArgb(21,211,235,255)))g.FillPolygon(gloss,new[]{new PointF(266,153),new PointF(422,153),new PointF(297,269),new PointF(266,269)});
        using(var gloss=new SolidBrush(Color.FromArgb(14,230,240,255)))g.FillPolygon(gloss,new[]{new PointF(431,153),new PointF(446,153),new PointF(318,269),new PointF(305,269)});
        Disk(367,143,3.8f,0x090909,0x606062);Disk(367,143,2.4f,0x274076,0x030303);
        Label("PS VITA",368,281,55,6.6f,C(0xc0bfc1),1);
        Label("SONY",245,149,25,5.1f,white,1);
        for(int i=0;i<2;i++)for(int j=0;j<4;j++)for(int k=0;k<3;k++){
            if(k!=1&&(j==0||j==3))continue;
            Disk((i==0?206:530)+(k-1)*3,223+j*3,1.08f,0x040403,0x797875);
        }
        Disk(231,275,9,0x69696a,0x080606);Disk(231,275,8,0x08080c,0x132339);
        Label("PS",231,272,11,5,C(0x82c4ff),1);
        Analog(244,239);Analog(492,239);
        Disk(231,189,25,0x010102,0x666762);Disk(231,189,24,0x1b1b1c,0x080808);
        for(int j=0;j<4;j++){
            var st=g.Save();g.TranslateTransform(231,189);g.RotateTransform(j*90);
            int color=(j==0||j==2)?0x59d3ff:0x9bd26f;
            Box(-7,-22,14,18,3,0x090a0d,0x080808);Box(-6,-21,12,16,2,color,0x171d1d);
            Stroke(white,1,-3,-14,0,-17,3,-14);g.Restore(st);
        }
        Button(0,504,169,0xffc72b,0x9c5e0e);Button(1,524,189,0xf26329,0x971c0e);
        Button(2,484,189,0x689edf,0x132f76);Button(3,504,209,0x8ecd45,0x416208);
        Box(456,276,19,7,3,0xa0a09c,0x0c0c0c);Box(480,276,19,7,3,0xa0a09c,0x0c0c0c);
        Label("SELECT",465,270,18,3.4f,white,1);Label("START",489,270,16,3.4f,white,1);
    }
    static void Key(string s,int y,int x,int py,Color col,bool right=false,float size=12){
        Wire(right?554:179,y+size*.5f,x,py);
        if(!right&&y>=154&&y<=222){
            var st=g.Save();g.TranslateTransform(168,y+size*.5f);
            g.RotateTransform(y==154?-90:y==177?180:y==199?0:90);
            Stroke(col,1.8f,-5,0,5,0);Stroke(col,1.8f,1,-4,5,0,1,4);g.Restore(st);
            Label(s,157,y,148,size,col,2);
        }else Label(s,right?558:175,y,right?143:168,size,col,right?0:2);
    }
    static void Diagram(){
        {

            string[] s={T("ТЕКУЩЕЕ ОРУЖИЕ","CURRENT WEAPON"),T("ТЕКУЩИЙ ПРЕДМЕТ","CURRENT ITEM"),T("ЗДОРОВЬЕ","HEALTH"),T("УРОВЕНЬ РОЗЫСКА","WANTED LEVEL")};
            int[] heights={138,194,246,294};
            for(int i=0;i<4;i++){Wire(866,heights[i],897,heights[i]);Label(s[i],710,heights[i]-5,152,11.1f,white);}
        }
        Vita();
        Key(T("АЛЬТ. ОГОНЬ","ALT FIRE"),120,232,125,white,false,13);
        Key(T("ВЫБРОСИТЬ ПРЕДМЕТ","DROP ITEM"),154,231,173,cyan);
        Key(T("ПРЕДЫДУЩИЙ ПРЕДМЕТ","PREVIOUS ITEM"),177,214,189,green);
        Key(T("СЛЕДУЮЩИЙ ПРЕДМЕТ","NEXT ITEM"),199,247,189,green);
        Key(T("ВЫБРОСИТЬ ОРУЖИЕ","DROP WEAPON"),222,231,206,cyan);
        Key(T("ДВИЖЕНИЕ","MOVE"),256,244,239,white,false,13);
        Key(T("ОГОНЬ","FIRE"),120,503,125,white,true,13);
        Key(T("ПРИМЕНИТЬ / ОПЛАТИТЬ","USE ITEM / PAY"),151,509,166,amber,true);
        Key(T("ПРИСЕСТЬ","CROUCH"),174,531,188,orange,true);
        Wire(491,191,501,197,527,197,554,203);Label(T("ПИНОК","KICK"),558,197,138,11.2f,blue);
        Key(T("ПРЫЖОК","JUMP"),220,510,211,green,true);
        Key(T("ОБЗОР","LOOK"),256,492,239,white,true,13);
        Wire(465,281,450,318,434,318);Label(T("КАРТА","MAP"),430,312,91,12,white,2);
        Wire(489,281,497,318,511,318);Label(T("ПАУЗА","PAUSE"),515,312,85,12,white);

        Label(T("СПРЯТАТЬ ОРУЖИЕ","HOLSTER WEAPON"),710,153,151,10.5f,amber);
        Label(T("ПРИМЕНИТЬ / ОПЛАТИТЬ","USE ITEM / PAY"),710,209,152,10.5f,cyan);
        Box(235,382,254,144,6,0xbba791,0x333333);
        Box(237,384,250,140,5,0x23252a,0x08090c);
        for(int j=0;j<4;j++){
            int x=(j%2==0?238:424),y=(j<2?385:474);
            int[] col={0x489cc9,0x8ac753,0xd95623,0xd29437};
            Box(x,y,62,49,4,col[j],0x211c1c,77);
            int ax=x+31,ay=y+24;
            Disk(ax,ay,5,0xffffff,0xdddddd);
            using(var pen=new Pen(Color.FromArgb(185,255,255,255),1.3f))g.DrawEllipse(pen,ax-10,ay-10,20,20);
        }
        Label(T("КАСАНИЕ","TOUCH"),362,448,110,12,white,1);
        Wire(208,399,253,408);Wire(208,501,253,498);Wire(471,408,515,399);Wire(471,498,515,501);
        Label(T("ПРЕДЫДУЩЕЕ ОРУЖИЕ","PREVIOUS WEAPON"),203,393,186,12,white,2);
        Label(T("СЛЕДУЮЩЕЕ ОРУЖИЕ","NEXT WEAPON"),520,393,190,12,white);
        Label(T("ЛЕВЕЕ ЗНАЧКОВ","LEFT OF THE ICONS"),520,413,168,10.5f,amber);
        Label(T("САМОУБИЙСТВО","SUICIDE"),203,494,158,13,white,2);
        Label(T("ШИРИНКА","ZIPPER"),520,494,153,13,white);
    }

    // Row runs of visible pixels. The two sheets share no file containing PC data.
    static void WriteLayer(Bitmap sheet,string dest) {
        var lockBits=sheet.LockBits(new Rectangle(0,0,960,544),ImageLockMode.ReadOnly,PixelFormat.Format32bppArgb);
        byte[] raw=new byte[960*544*4];Marshal.Copy(lockBits.Scan0,raw,0,raw.Length);sheet.UnlockBits(lockBits);
        using(var wr=new BinaryWriter(File.Create(dest))){
            for(int y=0;y<544;y++){
                for(int x=0;x<960;){
                    while(x<960&&raw[(y*960+x)*4+3]==0)x++;
                    if(x>=960)break;
                    int first=x;
                    while(x<960&&raw[(y*960+x)*4+3]!=0)x++;
                    wr.Write((ushort)first);wr.Write((ushort)(x-first));
                    for(int i=first;i<x;i++){
                        int k=(y*960+i)*4;
                        wr.Write(raw[k+2]);wr.Write(raw[k+1]);wr.Write(raw[k]);wr.Write(raw[k+3]);
                    }
                }
                wr.Write((ushort)960);
            }
        }
    }
    static void Main(string[] args){
        for(int i=0;i<2;i++){
            en=i!=0;
            using(var hi=new Bitmap(2880,1632))using(var b=new Bitmap(960,544)){
                using(g=Graphics.FromImage(hi)){
                    g.InterpolationMode=InterpolationMode.HighQualityBicubic;g.SmoothingMode=SmoothingMode.AntiAlias;g.PixelOffsetMode=PixelOffsetMode.Half;
                    g.ScaleTransform(3,3);Diagram();
                }
                using(var dst=Graphics.FromImage(b)){dst.InterpolationMode=InterpolationMode.HighQualityBicubic;dst.PixelOffsetMode=PixelOffsetMode.Half;dst.DrawImage(hi,0,0,960,544);}
                WriteLayer(b,Path.Combine(args[0],en?"guide-en-75b.raw":"guide-ru-75b.raw"));
                if(args.Length>1)b.Save(Path.Combine(args[1],en?"diagram-en.png":"diagram-ru.png"));
            }
        }
    }
}
