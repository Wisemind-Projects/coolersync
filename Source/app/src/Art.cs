// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Drawing.Text;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.Reflection;
using System.IO;
using System.Collections.Generic;
namespace CoolerSync {
internal static class Art {
    public static readonly Color Ink=C(0xf2f4f6), Dim=C(0xc1c6cc), Muted=C(0x9da5af),
        Blue=C(0x008cff), Light=C(0x52ceff), Bg=C(0x101113), Surface=C(0x1b1d20),
        Meter=C(0x1c1f22), Raised=C(0x26292d), Hover=C(0x34383e), Selected=C(0x253138),
        Border=C(0x2e3135), Track=C(0x373b40), Green=C(0x5cdaa8);
    public static Color C(int n){return Color.FromArgb(255,(n>>16)&255,(n>>8)&255,n&255);}
    static readonly Dictionary<int,Font> fonts=new Dictionary<int,Font>();
    static readonly StringFormat[] formats=new StringFormat[3];
    public static readonly Icon Small,Large;
    public static readonly Bitmap Logo;
    static Art(){
        for(int i=0;i<3;i++)formats[i]=new StringFormat(StringFormat.GenericTypographic){Alignment=(StringAlignment)i,LineAlignment=StringAlignment.Center,FormatFlags=StringFormatFlags.NoWrap,Trimming=StringTrimming.EllipsisCharacter};
        Small=LoadIcon(SystemInformation.SmallIconSize.Width);Large=LoadIcon(SystemInformation.IconSize.Width);
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("CoolerSync-Logo-dark.png"))
        using(var img=Image.FromStream(stream))Logo=new Bitmap(img);
    }
    static Icon LoadIcon(int size){
        var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("CoolerSync-Icon.ico");
        return new Icon(stream,size,size);
    }
    public static void Release(){
        foreach(var f in fonts.Values)f.Dispose();foreach(var f in formats)f.Dispose();
        Small.Dispose();Large.Dispose();Logo.Dispose();
    }
    public static Font Face(int px,bool display){
        int key=display?-px:px;Font f;
        if(!fonts.TryGetValue(key,out f)){
            f=new Font(display?"Bahnschrift":px>=15?"Segoe UI Semibold":"Segoe UI",px,FontStyle.Regular,GraphicsUnit.Pixel);
            fonts.Add(key,f);
        }
        return f;
    }
    public static void Quality(Graphics g){
        g.SmoothingMode=SmoothingMode.AntiAlias;g.PixelOffsetMode=PixelOffsetMode.HighQuality;
        g.TextRenderingHint=TextRenderingHint.AntiAliasGridFit;g.InterpolationMode=InterpolationMode.HighQualityBicubic;
    }
    public static float Width(Graphics g,string s,int size,bool display=false){return g.MeasureString(s,Face(size,display),2000,formats[0]).Width;}
    public static void Text(Graphics g,string s,float x,float y,float width,float h,int size,Color color,bool display=false,int align=0){
        if(string.IsNullOrEmpty(s))return;
        using(var brush=new SolidBrush(color))g.DrawString(s,Face(size,display),brush,new RectangleF(x,y,width,h),formats[align]);
    }
    public static void Wrap(Graphics g,string text,Rectangle area,int size,Color c){
        using(var fmt=new StringFormat(StringFormat.GenericTypographic){LineAlignment=StringAlignment.Center,Trimming=StringTrimming.EllipsisWord})
        using(var brush=new SolidBrush(c))g.DrawString(UIStrings.Get(text),Face(size,false),brush,area,fmt);
    }
    public static GraphicsPath Path(float x,float y,float w,float h,float r){
        var p=new GraphicsPath();float d=r*2;
        p.AddArc(x,y,d,d,180,90);p.AddArc(x+w-d,y,d,d,270,90);p.AddArc(x+w-d,y+h-d,d,d,0,90);p.AddArc(x,y+h-d,d,d,90,90);p.CloseFigure();return p;
    }
    public static void Box(Graphics g,float x,float y,float w,float h,float r,Color color,Color? outline=null){
        using(var p=Path(x+.5f,y+.5f,w-1,h-1,r))using(var b=new SolidBrush(color)){
            g.FillPath(b,p);if(outline.HasValue)using(var pen=new Pen(outline.Value))g.DrawPath(pen,p);
        }
    }
    public static void Primary(Graphics g,int w,int h,bool hover){
        Box(g,0,0,w,h,7,hover?C(0x76d9ff):Light);
    }
    public static void Line(Graphics g,float x,float y,float xx,float yy,Color c,float w=1){
        using(var p=new Pen(c,w))g.DrawLine(p,x,y,xx,yy);
    }
    public static void Dot(Graphics g,float x,float y,float r,Color c){
        using(var b=new SolidBrush(c))g.FillEllipse(b,x-r,y-r,2*r,2*r);
    }
    public static void Glyph(Graphics g,string id,float x,float y,Color c,float scale=1){
        var save=g.Save();g.TranslateTransform(x,y);g.ScaleTransform(scale,scale);
        using(var p=new Pen(c,1.65f){StartCap=LineCap.Round,EndCap=LineCap.Round,LineJoin=LineJoin.Round}){
            switch(id){
                case "cpu":g.DrawRectangle(p,4,4,16,16);g.DrawRectangle(p,8,8,8,8);for(int i=8;i<=16;i+=4){g.DrawLine(p,i,1,i,4);g.DrawLine(p,i,20,i,23);g.DrawLine(p,1,i,4,i);g.DrawLine(p,20,i,23,i);}break;
                case "bolt":g.DrawPolygon(p,new[]{new Point(14,1),new Point(3,14),new Point(11,14),new Point(10,23),new Point(21,9),new Point(13,9)});break;
                case "gpu":g.DrawRectangle(p,2,5,20,13);g.DrawEllipse(p,5,8,7,7);g.DrawLine(p,16,9,19,9);g.DrawLine(p,16,13,19,13);g.DrawLine(p,7,21,14,21);break;
                case "pulse":g.DrawLines(p,new[]{new Point(1,13),new Point(6,13),new Point(10,4),new Point(14,20),new Point(17,11),new Point(23,11)});break;
                case "board":g.DrawRectangle(p,3,2,18,20);g.DrawRectangle(p,7,6,7,7);g.DrawLine(p,17,6,17,13);g.DrawLine(p,7,17,10,17);g.DrawLine(p,14,17,17,17);break;
                case "ram":g.DrawRectangle(p,1,5,22,13);for(int i=5;i<=19;i+=4)g.DrawLine(p,i,9,i,13);g.DrawLine(p,4,21,10,21);g.DrawLine(p,14,21,20,21);break;
                case "monitor":using(var rr=Path(1,3,22,15,3))g.DrawPath(p,rr);g.DrawLine(p,12,18,12,22);g.DrawLine(p,7,22,17,22);break;
                case "fan":g.DrawEllipse(p,10,10,4,4);for(int j=0;j<4;j++){g.DrawBezier(p,10,9,0,9,6,-3,12,3);g.DrawLine(p,12,3,12,7);g.TranslateTransform(12,12);g.RotateTransform(90);g.TranslateTransform(-12,-12);}break;
                case "info":g.DrawEllipse(p,2,2,20,20);g.DrawLine(p,12,11,12,17);g.DrawLine(p,12,7,12,7.4f);break;
                case "window":g.DrawLine(p,6,9,12,15);g.DrawLine(p,12,15,18,9);break;
            }
        }g.Restore(save);
    }
}
// Owner-drawn buttons retain native keyboard navigation and accessibility roles.
internal sealed class ActionKey:Button {
    internal Action<Graphics,bool> Render;
    bool over;
    // A click on the owner of an open menu dismisses it on mouse-down.
    // Ignore only the Click raised during that same mouse-up.
    internal bool DismissingMenu,CaptionTarget;
    protected override void WndProc(ref Message m){
        // Forward the maximize hit test to the top-level window for Snap Layouts.
        if(CaptionTarget&&m.Msg==0x84){m.Result=(IntPtr)(-1);return;}
        base.WndProc(ref m);
    }
    protected override void OnClick(EventArgs e){
        if(!DismissingMenu)base.OnClick(e);
    }
    protected override void OnMouseUp(MouseEventArgs e){
        try{base.OnMouseUp(e);}finally{DismissingMenu=false;}
    }
    internal ActionKey(string label,Action clicked){
        AccessibleName=label;Text=label;Cursor=Cursors.Hand;
        SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer,true);
        FlatStyle=FlatStyle.Flat;FlatAppearance.BorderSize=0;BackColor=Art.Bg;UseVisualStyleBackColor=false;
        Click+=delegate{clicked();};MouseEnter+=delegate{over=true;Invalidate();};MouseLeave+=delegate{over=false;Invalidate();};
    }
    protected override void OnPaint(PaintEventArgs e){
        var g=e.Graphics;Art.Quality(g);g.Clear(BackColor);if(Render!=null)Render(g,over&&Enabled);
        if(Focused&&ShowFocusCues)using(var p=new Pen(Art.Ink){DashStyle=DashStyle.Dot})g.DrawRectangle(p,3,3,Width-7,Height-7);
    }
}
}
