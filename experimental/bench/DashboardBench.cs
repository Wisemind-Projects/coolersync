// SPDX-License-Identifier: MPL-2.0
// Standalone entry point. Never run Start.Main or acquire the installed
// dashboard's mutex, show event or USB output signal.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace CoolerSync {
internal sealed class DashboardBench : Dashboard {
    DashboardBench() : base(false,false) {
        ShowInTaskbar=false;
        Enabled=false;
        StartPosition=FormStartPosition.Manual;
        ClientSize=new Size(876,480);
        Location=new Point(-26000,-26000);
    }
    protected override bool ShowWithoutActivation {get{return true;}}
    protected override CreateParams CreateParams {
        get {
            var cp=base.CreateParams;
            cp.ExStyle|=0x08000000; // WS_EX_NOACTIVATE
            return cp;
        }
    }
    protected override void OnPaint(PaintEventArgs e) {
        base.OnPaint(e);
        BenchPaints++;
    }

    [STAThread]
    static int Main(string[] args) {
        int count;
        if(args.Length!=1 || !Int32.TryParse(args[0],NumberStyles.None,CultureInfo.InvariantCulture,out count)
            || count<5 || count>120)return 2;
        try {
            English.Use();
            Exception failure=null;
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
            Application.ThreadException+=(sender,e)=>{failure=e.Exception;Application.ExitThread();};
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            string path=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"DashboardBench.csv");
            using(var file=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var csv=new StreamWriter(file,new UTF8Encoding(false)) {AutoFlush=true})
            using(var window=new DashboardBench()) {
                window.ConfigureBenchmark(count,csv);
                Application.Run(window);
                if(failure!=null)throw failure;
                if(!window.BenchComplete)throw new InvalidOperationException("Dashboard closed early.");
            }
            return 0;
        } catch(Exception e) {
            Console.Error.WriteLine(e);
            return 1;
        } finally { Art.Release(); }
    }
}

internal partial class Dashboard {
    [DllImport("gdi32.dll")]static extern bool GdiFlush();
    internal int BenchPaints;
    internal bool BenchComplete;

    internal void ConfigureBenchmark(int count,TextWriter csv) {
        if(live || OnAir || tray!=null)throw new InvalidOperationException("Expected a read-only preview.");
        // Pin the same CPU Package, System temperature and fan as the test PC.
        // Missing channels must remain missing rather than silently switching.
        prefs=new Preferences {
            Cpu="/intelcpu/0/temperature/8",
            Board="/lpc/nct6687d/0/temperature/1",
            Fan="/lpc/nct6687d/0/fan/4",
            Interval=1000
        };
        timer.Interval=prefs.Interval;
        // Fully clipped windows can skip WM_PAINT. Render the full control tree
        // to a reusable surface so the real OnPaint path is always measured.
        var surface=new Bitmap(876,480);
        Disposed+=delegate {surface.Dispose();};
        int frame=-3;
        EventHandler poll=async delegate {
            if(busy || closing)return;
            busy=true;
            try {
                var elapsed=Stopwatch.StartNew();
                var sample=await Task.Run(()=>reader.Sample(prefs,channel));
                if(closing)return;
                Display(sample);
                int before=BenchPaints;
                DrawToBitmap(surface,ClientRectangle);
                bool flushed=GdiFlush();
                elapsed.Stop();
                if(!flushed || before==BenchPaints || !Visible || WindowState!=FormWindowState.Normal ||
                    ClientSize!=new Size(876,480) || Screen.FromControl(this).Bounds.IntersectsWith(Bounds))
                    throw new InvalidOperationException(String.Format(
                        "Dashboard repaint failed. Flush={0}, paints={1}, visible={2}, state={3}, client={4}, bounds={5}.",
                        flushed,BenchPaints-before,Visible,WindowState,ClientSize,Bounds));

                // The flushed header marks the end of warm-up for the parent.
                if(frame==-1)csv.WriteLine("ms,cpu,board,rpm,coverage,packet");
                if(frame>=0) {
                    var t=sample.T;
                    int coverage=8-Protocol.Missing(t).Length;
                    bool packet=coverage==8 && sample.Fresh && sample.Frame==Protocol.Hex(Protocol.Encode(t));
                    csv.WriteLine(String.Format(CultureInfo.InvariantCulture,"{0:F6},{1},{2},{3},{4},{5}",
                        elapsed.Elapsed.TotalMilliseconds,t.cpuTempC,t.boardTempC,t.fanRpm,coverage,packet?1:0));
                }
                if(++frame==count) {
                    timer.Stop();
                    watch.Stop();
                    // Leave the process alive for the final resource snapshot.
                    await Task.Delay(200);
                    BenchComplete=true;
                }
            } finally {
                busy=false;
                if((BenchComplete || closing) && !IsDisposed)Quit();
            }
        };
        // The normal Tick callback returns immediately on a non-live form.
        timer.Tick+=poll;
        Shown+=delegate {
            // Apply dimensions after the custom non-client frame is installed.
            Bounds=new Rectangle(-26000,-26000,876,480);
            timer.Start();watch.Start();poll(this,EventArgs.Empty);
        };
    }
}
}
