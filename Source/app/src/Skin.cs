// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.Collections.Generic;
namespace CoolerSync {
internal partial class Dashboard {
    static Color dim=Art.Dim,ink=Art.Ink,muted=Art.Muted,blue=Art.Blue,panel=Art.Surface,border=Art.Border,accent=Art.Light;
    static void T(Graphics g,string s,float x,float y,float w,float h,int px,Color c,bool heading=false,int align=0){Art.Text(g,UIStrings.Get(s),x,y,w,h,px,c,heading,align);}
    static void Chevron(Graphics g,int x,int y,bool up,Color c){
        int d=up?-1:1;
        Art.Line(g,x-5,y-2*d,x,y+3*d,c,1.5f);Art.Line(g,x,y+3*d,x+5,y-2*d,c,1.5f);
    }
    void LanguageKey(Graphics g,bool hover){
        bool open=languages.Visible;
        int w=language.Width;
        if(hover||open)Art.Box(g,0,0,w,32,6,Art.Hover);
        if(!Narrow){
            using(var p=new Pen(dim,1.2f)){
                g.DrawEllipse(p,9,9,14,14);g.DrawEllipse(p,13,9,6,14);g.DrawLine(p,9,16,23,16);
            }
            T(g,language.Text,31,0,w-49,32,13,dim);
        }else T(g,UIStrings.Portuguese?"PT":"EN",10,0,30,32,12,ink);
        Chevron(g,w-14,16,open,dim);
    }
    static void Card(Graphics g,Rectangle r){Art.Box(g,r.X,r.Y,r.Width,r.Height,12,panel,border);}
    void CaptionButton(Graphics g,int icon,bool hover){
        int x=23,y=Header/2;
        if(hover)g.Clear(icon==2?Art.C(0xc42b1c):Art.Hover);
        var state=g.Save();
        g.SmoothingMode=SmoothingMode.None;
        using(var pen=new Pen(ink)){
            if(icon==0)g.DrawLine(pen,x-5,y,x+5,y);
            else if(icon==2){
                g.SmoothingMode=SmoothingMode.AntiAlias;
                g.DrawLine(pen,x-5,y-5,x+5,y+5);g.DrawLine(pen,x-5,y+5,x+5,y-5);
            }else if(WindowState==FormWindowState.Maximized){
                g.DrawRectangle(pen,x-5,y-3,8,8);
                g.DrawLines(pen,new[]{new Point(x-3,y-4),new Point(x-3,y-5),new Point(x+5,y-5),new Point(x+5,y+3),new Point(x+4,y+3)});
            }else g.DrawRectangle(pen,x-5,y-5,10,10);
        }
        g.Restore(state);
    }
    void FanKey(Graphics g,bool hover,int key){
        bool selected=key==channel;
        var btn=key==0?fanA:fanB;
        int w=btn.Width,h=btn.Height;
        Art.Box(g,0,0,w,h,7,hover?Art.Hover:selected?Art.Selected:Art.Raised,selected?Art.C(0x346a82):Art.Track);
        int y=w<195?13:h/2;
        using(var p=new Pen(selected?accent:muted,1.4f))g.DrawEllipse(p,10,y-6,12,12);
        if(selected)Art.Dot(g,16,y,3,accent);
        int? val=last==null?null:key==0?last.CpuRpm:last.SystemRpm;
        string name=Hardware==null?"—":(key==0?Hardware.FanA:Hardware.FanB)??"—";
        if(w<195){
            T(g,name,30,2,w-36,21,11,selected?ink:dim);
            T(g,(val.HasValue?val.ToString():"—")+" RPM",30,20,w-34,h-21,12,selected?accent:ink);
        }else{
            T(g,name,32,0,w-132,h,14,selected?ink:dim);
            T(g,val.HasValue?val.ToString():"—",w-102,0,57,h,21,ink,true,2);
            T(g,"RPM",w-40,4,38,h-4,11,muted);
        }
    }
    void SendKey(Graphics g,bool hover){
        int w=send.Width,h=send.Height;
        Color c=send.Enabled?OnAir?ink:Art.Bg:muted;
        if(send.Enabled&&!OnAir)Art.Primary(g,w,h,hover);
        else Art.Box(g,0,0,w,h,7,hover?Art.Hover:Art.Raised,Art.Track);
        string label=UIStrings.Get(OnAir?"Stop sending":"Start sending");
        int size=Narrow?13:15;
        float x=(w-Art.Width(g,label,size)-23)/2,y=h/2;
        if(OnAir)Art.Box(g,x,y-6,12,12,2,accent);
        else using(var b=new SolidBrush(c))g.FillPolygon(b,new[]{new PointF(x,y-7),new PointF(x,y+7),new PointF(x+11,y)});
        T(g,label,x+22,0,w-x-22,h,size,c);
    }
    void DetailsKey(Graphics g,bool hover){
        if(Compact){
            if(hover)Art.Box(g,0,0,38,36,6,panel);
            if(expanded)Chevron(g,19,18,false,accent);
            else Art.Glyph(g,"info",9,8,accent,.84f);
            return;
        }
        if(hover)Art.Box(g,0,0,176,36,8,panel);
        T(g,expanded?"Back to dashboard":"Technical details",0,0,148,36,13,hover?ink:dim,false,2);
        Chevron(g,164,18,!expanded,dim);
    }
    static int? Get(Sample s,int code){
        if(s==null)return null;
        switch(code){case 0:return s.T.cpuTempC;case 1:return s.T.cpuLoadPercent;case 2:return s.T.cpuPowerW;case 3:return s.T.gpuTempC;case 4:return s.T.gpuLoadPercent;case 5:return s.T.boardTempC;default:return s.T.memoryLoadPercent;}
    }
    void Chart(Graphics g,int code,float x,float y,float w,float h,bool large){
        if(last==null)return;
        float lo=9999,hi=-1;
        foreach(var a in history){var n=Get(a,code);if(n.HasValue){lo=Math.Min(lo,n.Value);hi=Math.Max(hi,n.Value);}}
        if(hi<0)return;float mid=(lo+hi)/2,spread=Math.Max(large?10:8,hi-lo+4);
        if(units[code]=="%"){mid=50;spread=100;}
        var points=new List<PointF>();DateTime before=DateTime.MinValue;
        foreach(var s in history){
            var n=Get(s,code);
            if(!n.HasValue||(s.Time-before).TotalSeconds>4){Stroke(g,points,y,y+h,large);points.Clear();}
            before=s.Time;if(!n.HasValue)continue;
            float xx=x+w-(float)(last.Time-s.Time).TotalSeconds*w/60,yy=y+h*(.5f-(n.Value-mid)/spread);
            points.Add(new PointF(xx,yy));
        }
        Stroke(g,points,y,y+h,large);
        if(points.Count>0){var end=points[points.Count-1];Art.Dot(g,end.X,end.Y,large?3:2.5f,accent);}
    }
    internal static void Stroke(Graphics g,List<PointF> list,float top,float bottom,bool large){
        if(list.Count<2)return;
        var first=list[0];var end=list[list.Count-1];
        using(var path=new GraphicsPath()){
            path.AddLines(list.ToArray());path.AddLine(end.X,bottom,first.X,bottom);path.CloseFigure();
            // GDI+ tiles short brushes. Cover the entire plot, including antialiased edges.
            using(var b=new LinearGradientBrush(new PointF(0,top-1),new PointF(0,bottom+1),
                Color.FromArgb(70,blue),Color.FromArgb(0,blue)))g.FillPath(b,path);
        }
        using(var p=new Pen(large?accent:Art.C(0x2abaff),large?2f:1.6f){LineJoin=LineJoin.Round})g.DrawLines(p,list.ToArray());
    }
    void Meter(Graphics g){
        var r=meter;
        int pad=Inset;
        Art.Box(g,r.X,r.Y,r.Width,r.Height,12,Art.Meter,border);
        int? temp=Get(last,0);
        int dialWidth=wideMeter?Math.Min(r.Width*2/5,r.Height+48):r.Width;
        int dialPadding=r.Height>200?28:12;
        int radius=wideMeter?Math.Min(dialWidth,r.Height)/2-dialPadding:Math.Min((r.Width-68)/2,(r.Height-156)/2);
        int cx=r.Left+dialWidth/2,cy=r.Top+(wideMeter?r.Height/2+4:radius+24);
        float prop=temp.HasValue?Math.Min(1f,temp.Value/100f):0;
        int thick=Math.Max(6,Math.Min(14,radius/14));
        var arc=new Rectangle(cx-radius,cy-radius,2*radius,2*radius);
        using(var p=new Pen(Art.Track,thick){StartCap=LineCap.Round,EndCap=LineCap.Round})g.DrawArc(p,arc,138,264);
        if(prop>0){
            using(var brush=new LinearGradientBrush(arc,Art.C(0x086aff),Art.C(0x34e4ff),275f))
            using(var p=new Pen(brush,thick){StartCap=LineCap.Round,EndCap=LineCap.Round})g.DrawArc(p,arc,138,264*prop);
        }
        int ticks=radius<48?10:radius<72?30:radius<120?60:100;
        for(int i=0;i<=ticks;i++){
            double angle=(138+264.0*i/ticks)*Math.PI/180;
            float dx=(float)Math.Cos(angle),dy=(float)Math.Sin(angle),outer=radius-thick/2-(radius<48?3:6);
            bool major=i%(ticks/10)==0;
            float inner=outer-(radius<48?3:major?thick:thick/2);
            Art.Line(g,cx+dx*inner,cy+dy*inner,cx+dx*outer,cy+dy*outer,i<=ticks*prop&&temp.HasValue?accent:Art.C(0x616970),major?1.7f:1);
        }
        if(prop>0){
            double a=(138+264*prop)*Math.PI/180;float x=cx+radius*(float)Math.Cos(a),y=cy+radius*(float)Math.Sin(a);
            // A single crisp pointer follows the arc and stays readable at small sizes.
            float dx=(float)Math.Cos(a+.22),dy=(float)Math.Sin(a+.22),length=thick*.96f;
            Art.Line(g,x-dx*length,y-dy*length,x+dx*length,y+dy*length,Art.Meter,thick*.78f);
            Art.Line(g,x-dx*length,y-dy*length,x+dx*length,y+dy*length,ink,Math.Max(2,thick*.36f));
        }
        string value=temp.HasValue?temp.ToString():"—";
        int size=Math.Min(112,(int)(radius*(value.Length>=3?.52:.65))),unit=Math.Max(12,size*33/100);
        float width=Art.Width(g,value,size,true),uw=Art.Width(g,"°C",unit,true);
        float unitGap=radius<56?2:4;
        float left=cx-width/2-(wideMeter?(uw+unitGap)*.5f:0);
        T(g,"CPU",cx-66,cy-size*(radius<48?.87f:.92f),132,size*.39f,Math.Max(11,Math.Min(18,size/4)),dim,false,1);
        T(g,value,left,cy-size*.60f,width+4,size*1.34f,size,ink,true);
        T(g,"°C",left+width+unitGap,cy-size*.44f,uw+4,unit*1.4f,unit,dim,true);
        if(!wideMeter){
            T(g,"0°",cx-radius*.79f-32,cy+radius*.74f,64,20,12,muted,false,1);
            T(g,"100°",cx+radius*.79f-32,cy+radius*.74f,64,20,12,muted,false,1);
        }
        int l=wideMeter?r.Left+dialWidth+8:r.Left+pad,right=r.Right-pad;
        int label=wideMeter?r.Top+(r.Height>200?pad:8):cy+(int)(radius*.84f)+8;
        string model=Hardware==null?"Reading sensors…":(Hardware.Processor??"Unavailable").Replace("(R)","").Replace("(TM)","").Trim();
        int font=wideMeter&&r.Height>240?16:Narrow?13:15;
        while(font>11&&Art.Width(g,model,font)>right-l-6)font--;
        T(g,model,l,label,right-l,24,font,dim,false,wideMeter?0:1);
        int top=label+32;
        Art.Line(g,l,top,right,top,border);
        T(g,"Last 60 seconds",l,top+4,132,24,13,dim);
        int low=999,high=-1;
        foreach(var s in history)if(s.T.cpuTempC.HasValue){low=Math.Min(low,s.T.cpuTempC.Value);high=Math.Max(high,s.T.cpuTempC.Value);}
        string range=high>=0&&last!=null?(UIStrings.Portuguese?"Mín ":"Min ")+low+(UIStrings.Portuguese?"°    Máx ":"°    Max ")+high+"°":"—";
        T(g,range,right-164,top+4,164,24,13,dim,false,2);
        int bottom=r.Bottom-16;
        Art.Line(g,l,bottom,right,bottom,border);
        Chart(g,0,l+2,top+34,right-l-4,Math.Max(10,bottom-top-35),true);
    }
    static readonly string[] ids={"","cpu","bolt","gpu","pulse","board","ram"};
    static readonly string[] names={"","CPU usage","CPU power","GPU temperature","GPU usage","Motherboard","Memory usage"};
    static readonly string[] units={"","%","W","°C","%","°C","%"};
    void Tile(Graphics g,int code){
        var r=tiles[code-1];
        Card(g,r);
        int pad=Dense?12:20,x=r.X+pad,y=r.Y+pad-2,right=r.Right-pad;
        bool small=r.Height<104;
        int labelSize=Compact?12:Dense?13:15;
        bool icon=Art.Width(g,UIStrings.Get(names[code]),labelSize)+32<=right-x;
        if(icon)Art.Glyph(g,ids[code],x,y+1,muted,Dense?.75f:.83f);
        int labelLeft=x+(icon?28:0);
        T(g,names[code],labelLeft,y-2,right-labelLeft+3,24,labelSize,dim);
        if(code==5&&NeedsChoice(2)){
            T(g,"Selection needed",x,y+24,right-x,r.Bottom-y-30,Dense?13:15,attention);
            return;
        }
        var val=Get(last,code);
        string s=!val.HasValue?"—":code==2&&last.Watts.HasValue?last.Watts.Value.ToString("0.0",UIStrings.Format):val.ToString();
        bool percent=units[code]=="%";
        int top=y+22,bottom=r.Bottom-pad-6;
        bool tall=r.Height>=210;
        int h=tall?80:bottom-top;
        int size=Math.Min(s.Length>5?36:46,Math.Max(22,(int)(h*.7f)));
        int unit=Math.Max(12,size*43/100);
        while(size>16&&Art.Width(g,s,size,true)+Art.Width(g,units[code],unit)+10>right-x){
            size--;unit=Math.Max(11,size*43/100);
        }
        float w=Art.Width(g,s,size,true);
        T(g,s,x,top,w+5,h,size,ink,true);
        T(g,units[code],x+5+w,top+size*.22f,52,h-size*.22f,unit,dim);
        if(percent){
            int bars=(right-x)/5;
            float step=(right-x+2f)/bars;
            for(int k=0;k<bars;k++)Art.Box(g,x+step*k,r.Bottom-pad-3,step-1.8f,5,.5f,val.HasValue&&k<Math.Round(bars*val.Value/100f)?(k>bars*.35f?accent:blue):Art.Track);
        }
        if(tall){
            int chartTop=top+h+8;
            Chart(g,code,x+2,chartTop,right-x-4,bottom-chartTop-6,false);
        }else if(!percent){
            int start=Math.Max(x+(right-x)/2,x+(int)w+unit*2+14);
            int baseline=bottom+(small?3:1);
            if(right-start>=38){
                Art.Line(g,start,baseline,right,baseline,border);
                Chart(g,code,start,top+6,right-start-2,Math.Max(10,baseline-top-7),false);
            }
        }
    }
    void Info(Graphics g){
        Card(g,content);
        int l=content.Left+Inset,w=content.Width-2*Inset;
        int header=Dense?44:60,foot=Dense?66:84;
        T(g,"Technical details",l,content.Top,w,header,Dense?19:22,ink);
        string[] labels={"Processor","Graphics card","Motherboard","Sensor status","Display interface","Latest display packet","Last update sent"};
        var hw=Hardware??new Inventory();
        string[] values={hw.Processor??"Unavailable",hw.Graphics??"Unavailable",hw.Motherboard??"Unavailable",problem!=""?problem:last!=null?last.Status:Status,hw.Display??"Unavailable",last!=null&&last.Fresh&&last.Complete?last.Frame:"Unavailable",output.Last.HasValue?output.Last.Value.ToString("HH:mm:ss")+"    /    "+UIStrings.Count(output.Sent):"None this session"};
        int split=Compact?Math.Min(168,w*2/5):Math.Min(w/3,240),available=content.Height-header-foot;
        for(int i=0;i<labels.Length;i++){
            int top=content.Top+header+i*available/7,height=(i+1)*available/7-i*available/7;
            Art.Line(g,l,top,l+w,top,border);
            T(g,labels[i],l,top,split-8,height,Dense?12:14,dim);
            T(g,values[i],l+split,top,w-split,height,Dense?12:14,i==5?accent:ink);
        }
        int line=content.Bottom-foot,fs=Dense?11:13;
        Art.Line(g,l,line,l+w,line,border);
        T(g,"For Husky water coolers with an AA88:8666 USB display.",l,line+4,w,foot/4,fs,accent);
        Art.Wrap(g,"CoolerSync is an unofficial project, independent of and not sponsored or approved by Husky or KaBuM!",new Rectangle(l,line+4+foot/4,w,Compact?29:foot/4),fs,dim);
        T(g,"All trademarks belong to their respective owners.",l,line+4+foot/4+(Compact?29:foot/4),w,foot/4,fs,muted);
    }
    void DrawStatus(Graphics g,string status,bool ready){
        string label=UIStrings.Get(status);
        Color led=ready?Art.Green:status=="Partial"?attention:muted;
        int cy=Header/2,x=MarginX+LogoWidth+16;
        Art.Line(g,x,cy-9,x,cy+9,border);
        int dot=x+18;
        Art.Dot(g,dot,cy,3.5f,led);
        int available=options.Left-dot-14;
        if(available>=45)Art.Text(g,label,dot+10,cy-15,Math.Min(86,available),30,13,dim);
    }
    void PaintFooter(Graphics g){
        bool warn=problem!=""||last!=null&&(!last.Complete||live&&!last.Hardware.Compatible);
        int y=H-Footer/2,x=MarginX;
        string note=pending>=0?Guidance():problem!=""?problem:warn?(!last.Complete?last.Status:DisplayCatalog.Hint(last.Hardware.DisplayState)):null;
        if(note!=null){
            Art.Glyph(g,"info",x,y-9,attention,.75f);
            int end=pending>=0?resolve.Left:details.Left;
            Art.Wrap(g,note,new Rectangle(x+26,y-23,end-x-34,46),Narrow?11:12,attention);
        }else if(configuring){
            Art.Glyph(g,"info",x,y-9,muted,.75f);
            Art.Wrap(g,"Sensor choices are saved for your Windows account.",new Rectangle(x+26,y-23,details.Left-x-34,46),12,dim);
        }else{
            string state=last==null?UIStrings.Get("Reading sensors…"):"8/8 "+UIStrings.Get("readings");
            Art.Glyph(g,"cpu",x,y-9,muted,.75f);
            T(g,state,x+26,y-16,138,32,12,dim);
            if(last!=null){
                Art.Line(g,x+122,y-8,x+122,y+8,border);
                Art.Glyph(g,"monitor",x+142,y-9,muted,.75f);
                T(g,last.Hardware.Display??"Unavailable",x+170,y-16,details.Left-x-184,32,12,muted);
            }
        }
    }
    protected override void OnPaint(PaintEventArgs e){
        var g=e.Graphics;Art.Quality(g);g.Clear(Art.Bg);
        if(W<MinWidth||H<MinHeight||maximize==null)return;
        using(var p=new Pen(border))g.DrawRectangle(p,0,0,W-1,H-1);
        int logoW=LogoWidth,logoH=(int)Math.Round(logoW*Art.Logo.Height/(double)Art.Logo.Width);
        g.DrawImage(Art.Logo,new Rectangle(MarginX-2,(Header-logoH)/2,logoW,logoH));
        bool fresh=last!=null&&last.Fresh;
        DrawStatus(g,!live?"Preview":fresh&&last.Complete?"Live":fresh?"Partial":"Waiting",fresh&&last.Complete);
        Art.Line(g,mini.Left-8,Header/2-9,mini.Left-8,Header/2+9,border);
        Art.Line(g,0,Header,W-1,Header,border);
        if(configuring)PaintOptions(g);else if(expanded)Info(g);
        if(ArrangeReadings(configuring||expanded)){
            Meter(g);
            if(showTiles)for(int i=1;i<=6;i++)Tile(g,i);
        }
        Card(g,fanCard);Card(g,usbCard);
        int pad=Compact||Short?8:Dense?12:16;
        Art.Glyph(g,"fan",fanCard.Left+pad,fanCard.Top+10,muted,.83f);
        T(g,"Fan speed source",fanCard.Left+pad+28,fanCard.Top,fanCard.Width-60,40,15,dim);
        int x=usbCard.Left+pad,cy=usbCard.Top+usbCard.Height/2;
        Color dot=Sending?Art.Green:problem.Length>0||pending>=0?attention:OnAir?accent:muted;
        string state=problem.Length>0?"Sending stopped":Status;
        if(Compact){
            Art.Glyph(g,"monitor",x,usbCard.Top+11,muted,.77f);
            T(g,"USB",x+24,usbCard.Top,40,40,12,ink);
            Art.Dot(g,x+66,usbCard.Top+20,3,dot);
            T(g,state,x+76,usbCard.Top,usbCard.Width-76-2*pad,40,11,dim);
        }else{
            Art.Glyph(g,"monitor",x,cy-24,muted,.83f);
            T(g,"USB display",x+28,cy-30,send.Left-x-32,32,Narrow?13:16,ink);
            Art.Dot(g,x+5,cy+16,3.5f,dot);
            T(g,state,x+17,cy+1,send.Left-x-20,30,Narrow?11:14,dim);
        }
        PaintFooter(g);
    }
}
}
