// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Windows.Forms;
namespace CoolerSync {
internal partial class Dashboard {
    const int DefaultWidth=1040,DefaultHeight=704;
    int W {get{return ClientSize.Width;}}
    int H {get{return ClientSize.Height;}}
    const int MinWidth=480,MinHeight=480;
    bool Compact {get{return W<680;}}
    bool Short {get{return H<540;}}
    bool Narrow {get{return W<900;}}
    bool Dense {get{return Narrow||H<620;}}
    int MarginX {get{return Compact?12:Dense?16:20;}}
    int Gap {get{return Short||Compact?8:12;}}
    int Header {get{return Compact||Short?46:56;}}
    int LogoWidth {get{return Compact?96:Narrow?112:130;}}
    int Inset {get{return Compact||Short?12:Dense?16:24;}}
    int Footer {get{return Short?48:50;}}
    Rectangle workspace,content,meter,fanCard,usbCard;
    bool wideMeter,showTiles;
    readonly Rectangle[] tiles=new Rectangle[6];
    ActionKey maximize;
    void SetupLayout(){
        maximize=Key("Maximize",Zoom,(g,h)=>{
            CaptionButton(g,1,h||maxOver||maxPressed);
        },"Maximize");
        maximize.CaptionTarget=true;
        MinimumSize=new Size(MinWidth,MinHeight);
        ResizeRedraw=true;
        if(live){
            var area=Screen.FromPoint(Cursor.Position).WorkingArea;
            ClientSize=new Size(Math.Min(DefaultWidth,area.Width-24),Math.Min(DefaultHeight,area.Height-24));
        }
        Resize+=delegate{if(layoutSize!=ClientSize)Arrange();};
        Arrange();
    }
    void Zoom(){
        WindowState=WindowState==FormWindowState.Maximized?FormWindowState.Normal:FormWindowState.Maximized;
    }
    Size layoutSize;
    void Arrange(){
        if(W<MinWidth||H<MinHeight||WindowState==FormWindowState.Minimized)return;
        layoutSize=ClientSize;
        if(choices.Visible)choices.Close();
        if(languages.Visible)languages.Close();
        SuspendLayout();
        try{
            int m=MarginX,g=Gap,v=Header/2-16,inner=W-2*m;
            hideKey.Bounds=new Rectangle(W-46,0,46,Header-1);
            maximize.Bounds=new Rectangle(W-92,0,46,Header-1);
            mini.Bounds=new Rectangle(W-138,0,46,Header-1);
            int lw=Narrow?68:132,ow=Compact?36:148;
            language.Bounds=new Rectangle(mini.Left-16-lw,v,lw,32);
            options.Bounds=new Rectangle(language.Left-4-ow,v,ow,32);
            int lower=Short?88:Dense?96:112,lowerTop=H-Footer-lower;
            workspace=new Rectangle(m,Header+g,inner,lowerTop-Header-2*g);
            content=workspace;
            // Keep related controls together. Use spare height for live readings.
            int preferred=Dense?352:432;
            if(workspace.Height>=preferred+g+116)content.Height=preferred;
            int split=(inner-g)*51/100;
            fanCard=new Rectangle(m,lowerTop,split,lower);
            usbCard=new Rectangle(fanCard.Right+g,lowerTop,W-m-fanCard.Right-g,lower);
            int fpad=Compact||Short?8:Dense?12:16,fw=(split-fpad*2-8)/2;
            fanA.Bounds=new Rectangle(m+fpad,lowerTop+40,fw,lower-40-fpad);
            fanB.Bounds=new Rectangle(fanA.Right+8,fanA.Top,split-fpad*2-8-fw,fanA.Height);
            int sw=Narrow?140:164,sh=44;
            send.Bounds=Compact?new Rectangle(usbCard.Left+fpad,fanA.Top,usbCard.Width-2*fpad,fanA.Height):
                new Rectangle(usbCard.Right-fpad-sw,lowerTop+(lower-sh)/2,sw,sh);
            int dw=Compact?38:176;
            details.Bounds=new Rectangle(W-m-dw,H-Footer/2-18,dw,36);
            int rw=Narrow?144:168;
            resolve.Bounds=new Rectangle(details.Left-12-rw,details.Top,rw,36);
            int pad=Inset,inside=inner-2*pad,column=(inside-2*g)/2;
            int bh=Short?30:Dense?36:44,top=content.Top+(Short?36:Dense?46:64),bottom=content.Bottom-pad-bh;
            int spacing=(bottom-top-(Dense?12:20))/3;
            for(int i=0;i<6;i++){
                int left=m+pad+(column+2*g)*(i%2);
                selectors[i].Bounds=new Rectangle(left,top+spacing*(i/2)+(Dense?20:26),column,bh);
            }
            export.Bounds=new Rectangle(m+pad,bottom,Narrow?144:180,bh);
            startup.Bounds=new Rectangle(export.Right+12,bottom,Narrow?192:228,bh);
            UpdateZoom();
        }finally{ResumeLayout(false);}
        Invalidate(true);
    }
    bool ArrangeReadings(bool belowPanel){
        var area=workspace;
        int gap=Gap;
        if(belowPanel){
            area.Y=content.Bottom+gap;
            area.Height=workspace.Bottom-area.Y;
            if(area.Height<=0)return false;
        }
        showTiles=!belowPanel||area.Height>=(Dense?304:348);
        bool portrait=area.Height>=660&&area.Height>area.Width*.62;
        wideMeter=!showTiles||Narrow||Short||portrait;
        int cols=(Narrow||Short)&&!portrait&&(!Compact||area.Height<410)?3:2,rows=6/cols;
        meter=area;
        if(!showTiles)return true;
        if(wideMeter)meter.Height=Math.Min(400,(area.Height-rows*gap)*(portrait?32:39)/100);
        else meter.Width=(area.Width-2*gap)*38/100;
        int tx=wideMeter?area.Left:meter.Right+gap,ty=wideMeter?meter.Bottom+gap:area.Top;
        int tw=area.Right-tx+gap,th=area.Bottom-ty+gap;
        for(int i=0;i<tiles.Length;i++){
            int c=i%cols,r=i/cols;
            tiles[i]=Rectangle.FromLTRB(tx+tw*c/cols,ty+th*r/rows,tx+tw*(c+1)/cols-gap,ty+th*(r+1)/rows-gap);
        }
        return true;
    }
    void UpdateZoom(){
        string title=UIStrings.Get(WindowState==FormWindowState.Maximized?"Restore":"Maximize");
        maximize.AccessibleName=title;tips.SetToolTip(maximize,title);
    }
    void ExerciseLayout(){
        if(live)throw new InvalidOperationException();
        var original=ClientSize;
        foreach(int w in new[]{480,500,540,640,679,680,800,899,900,1040,1080,1366,1920}){
            foreach(int h in new[]{480,516,540,619,620,704,900,936,1080,1872}){
                ClientSize=new Size(w,h);
                if(W!=w||H!=h||layoutSize!=ClientSize)throw new Exception("Layout size mismatch");
                foreach(Control c in Controls)
                    if(!ClientRectangle.Contains(c.Bounds))throw new Exception("Control outside viewport: "+c.Text);
                if(ArrangeReadings(true)){
                    if(content.IntersectsWith(meter)||!workspace.Contains(meter))throw new Exception("Meter overlaps settings");
                    if(showTiles)foreach(var tile in tiles)
                        if(content.IntersectsWith(tile)||!workspace.Contains(tile)||meter.IntersectsWith(tile))throw new Exception("Panel overlap");
                }
                if(selectors[2].Top-selectors[0].Top>144)throw new Exception("Excessive settings spacing");
                ArrangeReadings(false);
                for(int i=0;i<6;i++){
                    if(meter.IntersectsWith(tiles[i])||!workspace.Contains(tiles[i])||!content.Contains(selectors[i].Bounds))
                        throw new Exception("Dashboard overflow");
                    for(int j=0;j<i;j++)if(tiles[i].IntersectsWith(tiles[j])||selectors[i].Bounds.IntersectsWith(selectors[j].Bounds))
                        throw new Exception("Overlapping rows");
                }
                if(export.Top<=selectors[5].Bottom||options.Left<MarginX+LogoWidth+72||!fanCard.Contains(fanB.Bounds)||!usbCard.Contains(send.Bounds))
                    throw new Exception("Control alignment");
            }
        }
        ClientSize=original;
        CheckFrame();
        if(HitTest(new Point(W-2,H-2))!=17||HitTest(new Point(50,20))!=2)throw new Exception("Invalid window handles");
        Console.WriteLine("OK  130 responsive window sizes, controls, drag and resize targets.");
    }
    int HitTest(Point p){
        if(WindowState!=FormWindowState.Maximized){
            bool l=p.X<7,r=p.X>=W-7,t=p.Y<7,b=p.Y>=H-7;
            if(t)return l?13:r?14:12;
            if(b)return l?16:r?17:15;
            if(l||r)return l?10:11;
        }
        if(maximize.Bounds.Contains(p))return HTMAXBUTTON;
        return p.Y<Header&&GetChildAtPoint(p,GetChildAtPointSkip.Invisible)==null?HTCAPTION:1;
    }
}
}
