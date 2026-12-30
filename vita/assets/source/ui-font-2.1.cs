using System;
using System.IO;
using System.Drawing;
using System.Drawing.Text;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
class VitaFont {
    static void Main(string[] args) {
        const int W=512,H=384;
        var widths=new byte[192];
        using(var b=new Bitmap(W,H,PixelFormat.Format32bppArgb))
        using(var g=Graphics.FromImage(b))
        using(var face=new Font("Arial",23,FontStyle.Bold,GraphicsUnit.Pixel))
        using(var fmt=(StringFormat)StringFormat.GenericTypographic.Clone()) {
            g.Clear(Color.Transparent); g.TextRenderingHint=TextRenderingHint.AntiAliasGridFit;
            fmt.FormatFlags |= StringFormatFlags.MeasureTrailingSpaces;
            for(int i=0;i<161;i++) {
                int cp=i<95?32+i:i<159?1040+i-95:i==159?1025:1105;
                string t=char.ConvertFromUtf32(cp);
                int advance=(int)Math.Ceiling(g.MeasureString(t,face,4096,fmt).Width);
                widths[i]=(byte)Math.Max(4,Math.Min(31,advance));
                g.DrawString(t,face,Brushes.White,new PointF((i%16)*32+1,(i/16)*32+1),fmt);
            }
            var mem=b.LockBits(new Rectangle(0,0,W,H),ImageLockMode.ReadOnly,PixelFormat.Format32bppArgb);
            var p=new byte[W*H*4];Marshal.Copy(mem.Scan0,p,0,p.Length);b.UnlockBits(mem);
            using(var f=new BinaryWriter(File.Create(args[0]))) {
                f.Write(widths);
                for(int i=3;i<p.Length;i+=4)f.Write(p[i]);
            }
        }
    }
}