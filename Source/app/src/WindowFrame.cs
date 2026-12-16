// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace CoolerSync {
internal partial class Dashboard {
    // Keep the Windows resizing, caption and system menu styles. The dashboard
    // paints the entire window, including the title bar, in its client area.
    const int WS_OVERLAPPEDWINDOW=0x00CF0000,WS_POPUP=unchecked((int)0x80000000);
    const int WM_GETMINMAXINFO=0x24,WM_SETREDRAW=0x0B,WM_SETICON=0x80;
    const int WS_VISIBLE=0x10000000;
    const int WM_NCCALCSIZE=0x83,WM_NCHITTEST=0x84,WM_NCACTIVATE=0x86;
    const int WM_NCPAINT=0x85,WM_NCUAHDRAWCAPTION=0xAE,WM_NCUAHDRAWFRAME=0xAF;
    const int WM_NCMOUSEMOVE=0xA0,WM_NCLBUTTONDOWN=0xA1,WM_NCMOUSELEAVE=0x2A2;
    const int HTMAXBUTTON=9,HTCAPTION=2;
    bool maxOver,maxPressed;
    [StructLayout(LayoutKind.Sequential)]
    struct NativeRect {public int Left,Top,Right,Bottom;}
    [StructLayout(LayoutKind.Sequential)]
    struct MinMaxInfo {
        public Point Reserved,MaxSize,MaxPosition,MinTrackSize,MaxTrackSize;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct MouseTrack {
        public int Size,Flags;
        public IntPtr Window;
        public int Timeout;
    }
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
    [DllImport("user32.dll")] static extern bool TrackMouseEvent(ref MouseTrack data);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr window,int index);
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr window,int message,IntPtr param,IntPtr data);
    // WinForms also reads CreateParams to estimate a standard title bar when
    // restoring a window. Supply the native styles only to the actual HWND.
    bool buildingFrame;
    protected override void CreateHandle(){
        buildingFrame=true;
        try{base.CreateHandle();}finally{buildingFrame=false;}
    }
    protected override CreateParams CreateParams {
        get{
            var cp=base.CreateParams;
            if(buildingFrame)cp.Style=(cp.Style&~WS_POPUP)|WS_OVERLAPPEDWINDOW;
            return cp;
        }
    }
    protected override void SetClientSizeCore(int width,int height){
        Size=new Size(width,height);
    }
    void MaxHover(bool over){
        if(maxOver==over)return;
        maxOver=over;
        if(over){
            var t=new MouseTrack{Size=Marshal.SizeOf(typeof(MouseTrack)),Window=Handle,Flags=0x12};
            TrackMouseEvent(ref t);
        }
        maximize.Invalidate();
    }
    protected override void WndProc(ref Message m){
        // Keep the same frame if WinForms refreshes styles after creation.
        if(m.Msg==0x7c&&m.WParam.ToInt64()==-16){ // WM_STYLECHANGING, GWL_STYLE
            int next=Marshal.ReadInt32(m.LParam,4);
            Marshal.WriteInt32(m.LParam,4,(next&~WS_POPUP)|WS_OVERLAPPEDWINDOW);
        }
        if(m.Msg==WM_NCCALCSIZE){
            // Windows can extend a maximized sizing frame beyond the work area.
            // Clip only that overhang, keeping restored and snapped sizes exact.
            if(IsZoomed(m.HWnd)){
                var rect=(NativeRect)Marshal.PtrToStructure(m.LParam,typeof(NativeRect));
                var proposed=Rectangle.FromLTRB(rect.Left,rect.Top,rect.Right,rect.Bottom);
                var work=Screen.FromRectangle(proposed).WorkingArea;
                if(proposed.Contains(work)){
                    rect.Left=work.Left;rect.Top=work.Top;rect.Right=work.Right;rect.Bottom=work.Bottom;
                    Marshal.StructureToPtr(rect,m.LParam,false);
                }
            }
            m.Result=IntPtr.Zero;return;
        }
        // The client owns the full frame. Accept activation without allowing
        // the default handler to paint a second caption over the dashboard.
        switch(m.Msg){
            case WM_NCACTIVATE:
                m.Result=(IntPtr)1;
                return;
            case WM_NCPAINT:
            case WM_NCUAHDRAWCAPTION:
            case WM_NCUAHDRAWFRAME:
                m.Result=IntPtr.Zero;
                return;
            case WM_SETICON:
                // DefWindowProc can paint the frame directly during an icon update.
                // Preserve the taskbar icon and never enable redraw on a hidden form.
                if((GetWindowLong(m.HWnd,-16)&WS_VISIBLE)!=0){
                    SendMessage(m.HWnd,WM_SETREDRAW,IntPtr.Zero,IntPtr.Zero);
                    try{base.WndProc(ref m);}
                    finally{SendMessage(m.HWnd,WM_SETREDRAW,(IntPtr)1,IntPtr.Zero);}
                    return;
                }
                break;
            case 0x317: // WM_PRINT without PRF_NONCLIENT
                m.LParam=(IntPtr)(m.LParam.ToInt64()&~2L);
                break;
        }
        if(maximize!=null){
            bool over=m.WParam==(IntPtr)HTMAXBUTTON;
            switch(m.Msg){
                case WM_NCHITTEST:
                    m.Result=(IntPtr)HitTest(PointToClient(new Point(unchecked((int)m.LParam.ToInt64()))));
                    return;
                case WM_NCMOUSEMOVE:MaxHover(over);break;
                case WM_NCMOUSELEAVE:MaxHover(false);break;
                case WM_NCLBUTTONDOWN:
                    if(over){
                        Capture=true;maxPressed=true;maximize.Invalidate();
                        return;
                    }
                    break;
                case 0x0202: // WM_LBUTTONUP while the form owns capture
                    if(maxPressed){
                        bool click=maximize.Bounds.Contains(new Point(unchecked((int)m.LParam.ToInt64())));
                        maxPressed=false;Capture=false;MaxHover(false);
                        if(click)Zoom();
                        return;
                    }
                    break;
                case 0x0215: // WM_CAPTURECHANGED
                    maxPressed=false;MaxHover(false);break;
            }
        }
        base.WndProc(ref m);
        if(m.Msg==WM_GETMINMAXINFO){
            // Use this monitor's work area for every maximize path, including Win+Up.
            var screen=Screen.FromHandle(m.HWnd);
            var work=screen.WorkingArea;
            var bounds=(MinMaxInfo)Marshal.PtrToStructure(m.LParam,typeof(MinMaxInfo));
            bounds.MaxSize=new Point(work.Width,work.Height);
            bounds.MaxPosition=new Point(work.Left-screen.Bounds.Left,work.Top-screen.Bounds.Top);
            Marshal.StructureToPtr(bounds,m.LParam,false);
        }
    }
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd,IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    uint HeaderPixel(){
        var dc=GetDC(Handle);
        if(dc==IntPtr.Zero)throw new Exception("Cannot inspect dashboard surface.");
        try{return GetPixel(dc,MarginX+LogoWidth+8,16);}
        finally{ReleaseDC(Handle,dc);}
    }
    void CheckCaption(){
        if(live||Opacity!=0)throw new InvalidOperationException();
        Refresh();
        uint original=HeaderPixel();
        if(original==0xffffffff)throw new Exception("Dashboard surface unavailable.");
        // Inspect our own window immediately. A regular paint would hide the glitch.
        for(int i=0;i<20;i++){
            if(SendMessage(Handle,WM_NCACTIVATE,(IntPtr)(i%2),IntPtr.Zero)==IntPtr.Zero||
                HeaderPixel()!=original)throw new Exception("Windows caption appeared on focus change.");
        }
        SendMessage(Handle,WM_SETICON,(IntPtr)1,Art.Large.Handle);
        if(HeaderPixel()!=original)throw new Exception("Windows caption appeared on icon update.");
    }
    void ExerciseZoom(){
        if(live||Visible)throw new InvalidOperationException();
        var origin=Bounds;
        Opacity=0;
        try{
            foreach(var monitor in Screen.AllScreens){
                var area=monitor.WorkingArea;
                if(area.Width<MinWidth||area.Height<MinHeight)continue;
                var target=new Rectangle(area.Location,new Size(Math.Min(area.Width,DefaultWidth),Math.Min(area.Height,DefaultHeight)));
                Bounds=target;Show();Application.DoEvents();
                CheckFrame();CheckCaption();
                int x=maximize.Left+20,y=maximize.Top+18;
                var pt=PointToScreen(new Point(x,y));
                SendMessage(Handle,WM_NCLBUTTONDOWN,(IntPtr)HTMAXBUTTON,(IntPtr)((pt.X&0xffff)|(pt.Y<<16)));
                SendMessage(Handle,0x0202,IntPtr.Zero,(IntPtr)(x|(y<<16)));
                Application.DoEvents();
                var client=RectangleToScreen(ClientRectangle);
                if(WindowState!=FormWindowState.Maximized||client!=area)
                    throw new Exception("Maximize failed: "+client+" expected "+area);
                CheckCaption();
                maximize.PerformClick();Application.DoEvents();
                if(WindowState!=FormWindowState.Normal||Bounds!=target)
                    throw new Exception("Restore failed: "+Bounds+" expected "+target);
                foreach(var zone in new[]{
                    new Rectangle(area.X,area.Y,area.Width,area.Height/2),
                    new Rectangle(area.X,area.Y+area.Height/2,area.Width,area.Height-area.Height/2),
                    new Rectangle(area.X,area.Y,area.Width/2,area.Height)}){
                    if(zone.Width<MinWidth||zone.Height<MinHeight)continue;
                    Bounds=zone;Application.DoEvents();
                    if(RectangleToScreen(ClientRectangle)!=zone)throw new Exception("Zone mismatch "+zone);
                    CheckCaption();
                }
                Console.WriteLine("OK  Custom header on activation, icon update, maximize, restore and half-screen bounds on "+area.Size);
                Hide();
            }
        }finally{
            Hide();WindowState=FormWindowState.Normal;Bounds=origin;Opacity=1;
        }
    }
    void CheckFrame(){
        if((GetWindowLong(Handle,-16)&WS_OVERLAPPEDWINDOW)!=WS_OVERLAPPEDWINDOW)
            throw new Exception("Windows Snap styles unavailable");
        var screen=PointToScreen(new Point(maximize.Left+20,maximize.Top+16));
        var coords=(IntPtr)((screen.X&0xffff)|(screen.Y<<16));
        if(SendMessage(maximize.Handle,WM_NCHITTEST,IntPtr.Zero,coords)!=(IntPtr)(-1)||
           SendMessage(Handle,WM_NCHITTEST,IntPtr.Zero,coords)!=(IntPtr)HTMAXBUTTON)
            throw new Exception("Maximize hit testing failed");
        if(HitTest(new Point(options.Left-16,Header/2))!=HTCAPTION)
            throw new Exception("Missing title drag region");
        var pos=Marshal.AllocHGlobal(Marshal.SizeOf(typeof(MinMaxInfo)));
        try{
            Marshal.StructureToPtr(new MinMaxInfo(),pos,false);
            SendMessage(Handle,WM_GETMINMAXINFO,IntPtr.Zero,pos);
            var sizes=(MinMaxInfo)Marshal.PtrToStructure(pos,typeof(MinMaxInfo));
            var work=Screen.FromControl(this).WorkingArea;
            if(sizes.MinTrackSize.X>MinWidth||sizes.MinTrackSize.Y>MinHeight||
               sizes.MaxSize.X!=work.Width||sizes.MaxSize.Y!=work.Height)
                throw new Exception("Invalid Windows work area or minimum track size");
        }finally{Marshal.FreeHGlobal(pos);}
        Console.WriteLine("OK  Native sizing styles, work area, maximize hit target and signed screen coordinates.");
    }
}
}
