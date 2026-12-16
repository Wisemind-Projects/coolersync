// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
class WizardArt {
    static Color Blue=Color.FromArgb(0,140,255), Cyan=Color.FromArgb(82,206,255);
    static void Main(){
        using(var icon=new Bitmap(@"app\assets\CoolerSync-Icon.png"))
        using(var logo=new Bitmap(@"app\assets\CoolerSync-Logo-dark.png")){
            using(var b=new Bitmap(492,942,PixelFormat.Format24bppRgb))
            using(var g=Graphics.FromImage(b)){
                g.SmoothingMode=SmoothingMode.AntiAlias;
                g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                g.Clear(Color.FromArgb(16,17,19));
                using(var sweep=new LinearGradientBrush(new Point(46,440),new Point(355,128),Blue,Cyan)){
                    for(int i=0;i<=60;i++){
                        double angle=(138+264*i/60.0)*Math.PI/180;
                        float u=(float)Math.Cos(angle),v=(float)Math.Sin(angle),r=(i%6==0?157:167);
                        using(var p=new Pen(i<=36?Cyan:Color.FromArgb(56,80,102),i%6==0?4:2))
                            g.DrawLine(p,246+u*r,325+v*r,246+u*177,325+v*177);
                    }
                    using(var p=new Pen(Color.FromArgb(55,59,64),13){StartCap=LineCap.Round,EndCap=LineCap.Round})
                        g.DrawArc(p,50,129,392,392,138,264);
                    using(var p=new Pen(sweep,13){StartCap=LineCap.Round,EndCap=LineCap.Round})
                        g.DrawArc(p,50,129,392,392,138,158.4f);
                }
                g.DrawImage(icon,122,201,248,248);
                // Use the wordmark alone below the gauge. The emblem is already in its center.
                g.DrawImage(logo,new Rectangle(56,520,380,99),new Rectangle(230,0,1070,280),GraphicsUnit.Pixel);
                b.Save("Sidebar.bmp",ImageFormat.Bmp);
                b.Save("Sidebar.png",ImageFormat.Png);
            }
            using(var b=new Bitmap(110,110))using(var g=Graphics.FromImage(b)){
                g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                g.DrawImage(icon,0,0,110,110);b.Save("Header.png",ImageFormat.Png);
            }
        }
    }
}
