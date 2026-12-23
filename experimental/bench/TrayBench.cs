// SPDX-License-Identifier: MPL-2.0
// The production display transport is only reachable after explicit --send.
// Do not launch the normal startup path or signal another running instance.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace CoolerSync {
internal static class TrayBench {
    [STAThread]
    static int Main(string[] args) {
        int count;
        if(args.Length!=2 || !Int32.TryParse(args[0],NumberStyles.None,CultureInfo.InvariantCulture,out count)
            || count<5 || count>120 || (args[1]!="--send" && args[1]!="--smoke"))return 2;
        try {
            English.Use();
            Exception failure=null;
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
            Application.ThreadException+=(sender,e)=>{failure=e.Exception;Application.ExitThread();};
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            string root=AppDomain.CurrentDomain.BaseDirectory;
            using(var file=new FileStream(Path.Combine(root,"TrayBench.csv"),FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var csv=new StreamWriter(file,new UTF8Encoding(false)) {AutoFlush=true}) {
                // Isolate Log even if the executable was copied beside another
                // dashboard. Never replace or remove a pre-existing status file.
                string temp=Path.Combine(root,"tray-status-"+Guid.NewGuid().ToString("N"));
                Directory.CreateDirectory(temp);
                try {
                    Dashboard.DirectoryPath=temp;
                    using(var window=new Dashboard(count,args[1]=="--send",csv)) {
                        Application.Run(window);
                        if(failure!=null)throw failure;
                        if(!window.TrayBenchComplete)throw new InvalidOperationException("Closed early.");
                    }
                } finally {
                    File.Delete(Path.Combine(temp,"status.json.tmp"));
                    File.Delete(Path.Combine(temp,"status.json"));
                    Directory.Delete(temp);
                }
            }
            return 0;
        } catch(Exception e) {
            // Native error text may include a device path.
            Console.Error.WriteLine("Tray benchmark failed ({0}).",e.GetType().Name);
            return 1;
        } finally { Art.Release(); }
    }
}

internal partial class Dashboard {
    internal bool TrayBenchComplete;
    protected override bool ShowWithoutActivation {get{return true;}}

    internal Dashboard(int count,bool sendUsb,TextWriter csv) : this(false,false,null,true) {
        ShowInTaskbar=false;
        Enabled=false;
        StartPosition=FormStartPosition.Manual;
        Location=new Point(-26000,-26000);
        // Keep the normal menu and tooltip updates, but do not install click
        // handlers that can reveal the form or change transmission mid-run.
        tray.Dispose();
        menu.Opening+=(sender,e)=>{e.Cancel=true;};
        tray=new NotifyIcon {Icon=Art.Small,Text="CoolerSync",ContextMenuStrip=menu};
        prefs=new Preferences {
            Cpu="/intelcpu/0/temperature/8",
            Board="/lpc/nct6687d/0/temperature/1",
            Fan="/lpc/nct6687d/0/fan/4",
            Interval=1000
        };
        timer.Interval=prefs.Interval;
        autoStart=sendUsb;
        int frame=-4;
        EventHandler poll=async delegate {
            if(busy || closing)return;
            busy=true;
            try {
                var elapsed=Stopwatch.StartNew();
                var sample=await Task.Run(()=>reader.Sample(prefs,channel));
                if(closing)return;
                Display(sample);
                int coverage=8-Protocol.Missing(sample.T).Length;
                bool packet=coverage==8 && sample.Fresh && sample.T.synthetic==false &&
                    sample.T.source==WindowsData.Origin && sample.Frame==Protocol.Hex(Protocol.Encode(sample.T));
                bool inTray=!Visible && tray.Visible;
                if(!inTray)throw new InvalidOperationException("Expected a hidden dashboard and visible tray icon.");
                int before=output.Sent;
                if(sendUsb) {
                    // Reuse all production checks, including exclusivity,
                    // descriptor, conflict detection and path continuity.
                    bool valid=packet && sample.Hardware.Compatible;
                    ready=valid?Math.Min(3,ready+1):0;
                    if(autoStart && ready==3) {
                        output.Begin(sample);
                        autoStart=false;
                        requested=true;
                    }
                    if(requested) {
                        if(!valid || !output.Active)throw new IOException("Display or sample unavailable.");
                        output.Send(sample);
                        if(!output.Active || output.Sent!=before+1)throw new IOException("Send interrupted.");
                    } else if(frame>=-1)throw new IOException("Incomplete startup sequence.");
                }
                UpdateUI();
                Log(sample);
                elapsed.Stop();
                if(!File.Exists(Path.Combine(DirectoryPath,"status.json")) ||
                    File.Exists(Path.Combine(DirectoryPath,"status.json.tmp")))
                    throw new IOException("Status update failed.");
                if(frame==-1)csv.WriteLine("ms,coverage,packet,sent,tray");
                if(frame>=0)csv.WriteLine(String.Format(CultureInfo.InvariantCulture,"{0:F6},{1},{2},{3},{4}",
                    elapsed.Elapsed.TotalMilliseconds,coverage,packet?1:0,output.Sent-before,inTray?1:0));
                if(++frame==count) {
                    timer.Stop();
                    watch.Stop();
                    await Task.Delay(300);
                    TrayBenchComplete=true;
                }
            } catch {
                // Stop immediately, before WinForms dispatches ThreadException
                // for this asynchronous handler. Never retry a failed write.
                timer.Stop();
                watch.Stop();
                output.Dispose();
                throw;
            } finally {
                busy=false;
                if((TrayBenchComplete || closing) && !IsDisposed)Quit();
            }
        };
        // live=false disables the normal Tick, registry writes and balloons.
        timer.Tick+=poll;
        Shown+=delegate {
            Hide();
            tray.Visible=true;
            timer.Start();
            watch.Start();
            poll(this,EventArgs.Empty);
        };
    }
}
}
