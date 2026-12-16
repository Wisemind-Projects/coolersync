// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;
namespace CoolerSync {
internal partial class Dashboard {
    internal void RenderPreview(string dir){
        if(live)throw new InvalidOperationException();
        StartPosition=FormStartPosition.Manual;Location=new Point(-26000,-26000);ShowInTaskbar=false;
        Show();Application.DoEvents();
        var rng=new Random(42);
        var now=DateTime.UtcNow;
        for(int i=0;i<=60;i++){
            var t=new Telemetry{synthetic=true,cpuTempC=43+rng.Next(7),cpuLoadPercent=12+rng.Next(12),
                cpuPowerW=23+rng.Next(10),gpuTempC=44+rng.Next(5),gpuLoadPercent=6+rng.Next(8),
                boardTempC=34+rng.Next(3),memoryLoadPercent=48,fanRpm=1076};
            if(i==60){t.cpuTempC=46;t.cpuLoadPercent=14;t.cpuPowerW=23;t.gpuTempC=46;t.gpuLoadPercent=10;t.boardTempC=35;}
            Display(new Sample{Hardware=new Inventory{Processor=Environment.GetEnvironmentVariable("COOLERSYNC_PREVIEW_CPU")??"AMD Ryzen 7 5700X",Graphics="NVIDIA GeForce RTX 4070",Motherboard="ASUS TUF GAMING B550M-PLUS",Compatible=true,DisplayState="Compatible",Display="USB HID    AA88:8666    /    11 bytes",FanA="CPU",FanB="System 1",Sources={{"cpuTempC","cpu"},{"boardTempC","mb"},{"fanA","fan"}},Sensors={new Reading("cpu","cpu","Core (Tctl/Tdie)",46,"cpu","Ryzen"),new Reading("board","mb","System",35,"board","ASUS"),new Reading("fan","fan","CPU Fan",1076,"board","ASUS")}},T=t,Time=now.AddSeconds(i-60),CpuRpm=1076,SystemRpm=1174,Watts=t.cpuPowerW+.8,
                Frame=Protocol.Hex(Protocol.Encode(t)),Status="All sensors available"});
        }
        var complete=last;
        foreach(bool pt in new[]{false,true}){
            last=complete;
            ShowOptions(false);SetLanguage(pt);
            string tag=pt?"PT":"EN";
            using(var header=new Bitmap(W,Header)){
                DrawToBitmap(header,new Rectangle(0,0,W,H));
                header.Save(Path.Combine(dir,"Header-Preview-"+tag+".png"),ImageFormat.Png);
                using(var g=Graphics.FromImage(header)){
                    Art.Quality(g);
                    using(var b=new SolidBrush(Art.Bg))g.FillRectangle(b,MarginX+LogoWidth+8,1,options.Left-MarginX-LogoWidth-8,Header-2);
                    DrawStatus(g,"Live",true);
                }
                header.Save(Path.Combine(dir,"Header-"+tag+".png"),ImageFormat.Png);
            }
            menu.Show(this,Point.Empty);
            sendItem.Select();Application.DoEvents();
            using(var trayPreview=new Bitmap(menu.Width,menu.Height)){
                menu.DrawToBitmap(trayPreview,new Rectangle(Point.Empty,trayPreview.Size));
                trayPreview.Save(Path.Combine(dir,"Tray-"+tag+".png"),ImageFormat.Png);
            }
            menu.Close();
            foreach(string page in new[]{"Dashboard","Language","Details","Settings"}){
                ShowOptions(page=="Settings");expanded=page=="Details";UpdateUI();
                if(page=="Language")language.PerformClick();
                Application.DoEvents();
                using(var image=new Bitmap(W,H)){
                    DrawToBitmap(image,new Rectangle(0,0,W,H));
                    if(languages.Visible){
                        using(var pop=new Bitmap(languages.Width,languages.Height)){
                            languages.DrawToBitmap(pop,new Rectangle(Point.Empty,pop.Size));
                            using(var g=Graphics.FromImage(image))g.DrawImageUnscaled(pop,language.Left,language.Bottom+5);
                        }
                        languages.Close();
                    }
                    image.Save(Path.Combine(dir,page+"-"+tag+".png"),ImageFormat.Png);
                }
            }
            foreach(var size in new[]{new Size(480,480),new Size(540,936),new Size(1080,936),new Size(960,516),new Size(640,720),new Size(680,540),new Size(896,660),new Size(900,540),new Size(1366,728),new Size(1600,960),new Size(1080,1872)}){
                ClientSize=size;
                foreach(var page in new[]{"Dashboard","Details","Settings","Pending","Choose"}){
                    if(page=="Pending")Display(Test.Unlabeled(prefs));
                    ShowOptions(page=="Settings"||page=="Choose");expanded=page=="Details";
                    Application.DoEvents();
                    using(var image=new Bitmap(W,H)){
                        DrawToBitmap(image,new Rectangle(0,0,W,H));
                        image.Save(Path.Combine(dir,page+"-"+W+(W==1080&&H==936?"x936":"")+"-"+tag+".png"),ImageFormat.Png);
                    }
                }
                history.RemoveAt(history.Count-1);last=complete;
            }
            ClientSize=new Size(DefaultWidth,DefaultHeight);
            Display(Test.Unlabeled(prefs));
            foreach(bool settings in new[]{false,true}){
                ShowOptions(settings);Application.DoEvents();
                using(var image=new Bitmap(W,H)){
                    DrawToBitmap(image,new Rectangle(0,0,W,H));
                    image.Save(Path.Combine(dir,(settings?"Choose-":"Pending-")+tag+".png"),ImageFormat.Png);
                }
            }
            history.RemoveAt(history.Count-1);
        }
    }
}
class Preview {
    [STAThread]static void Main(string[] args){
        English.Use();Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        Directory.CreateDirectory(args[0]);
        using(var ui=new Dashboard(false,false,null,true))ui.RenderPreview(args[0]);
        Art.Release();
    }
}
}
