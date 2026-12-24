// SPDX-License-Identifier: MPL-2.0
// The production display transport is only reachable after explicit --send.
// Do not launch the normal startup path or signal another running instance.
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
internal static class TrayBench {
    [STAThread]
    static int Main(string[] args) {
        int count;
        if(args.Length!=2 || !Int32.TryParse(args[0],NumberStyles.None,CultureInfo.InvariantCulture,out count)
            || count<5 || count>21600 || (args[1]!="--send" && args[1]!="--smoke"))return 2;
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
                if(Directory.Exists(temp))throw new IOException("Status directory already exists.");
                Directory.CreateDirectory(temp);
                bool completed=false;
                try {
                    Dashboard.DirectoryPath=temp;
                    using(var window=new Dashboard(count,args[1]=="--send",csv)) {
                        Application.Run(window);
                        if(failure!=null)throw failure;
                        if(!window.TrayBenchComplete)throw new InvalidOperationException("Closed early.");
                    }
                    completed=true;
                } finally {
                    try { CleanStatus(temp); }
                    catch(Exception cleanup) {
                        if(completed)throw;
                        Console.Error.WriteLine("Status cleanup also failed ({0}).",cleanup.GetType().Name);
                    }
                }
            }
            return 0;
        } catch(Exception e) {
            // Native error text may include a device path.
            Console.Error.WriteLine("Tray benchmark failed ({0}).",e.GetType().Name);
            return 1;
        } finally { Art.Release(); }
    }

    static void CleanStatus(string temp) {
        // File.Replace can leave a short-lived backup. Do not recurse into
        // subdirectories, follow a junction or remove unrelated files.
        for(int attempt=0; ;attempt++) {
            if(!Directory.Exists(temp))return;
            if((File.GetAttributes(temp)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Unexpected status directory.");
            try {
                File.Delete(Path.Combine(temp,"status.json.tmp"));
                File.Delete(Path.Combine(temp,"status.json"));
                foreach(string path in Directory.GetFiles(temp,"status.json~RF*.TMP",SearchOption.TopDirectoryOnly))
                    File.Delete(path);
                Directory.Delete(temp);
                return;
            } catch(IOException) {
                if(attempt==2)throw;
                System.Threading.Thread.Sleep(100);
            }
        }
    }
}

// Capture resource counters in the measured child so the observer can lag
// behind without merging frames or losing the final process snapshot.
internal struct TrayCounters {
    [StructLayout(LayoutKind.Sequential)]
    struct MemoryCountersEx {
        public uint Size,PageFaultCount;
        public UIntPtr PeakWorkingSetSize,WorkingSetSize,QuotaPeakPagedPoolUsage,QuotaPagedPoolUsage,
            QuotaPeakNonPagedPoolUsage,QuotaNonPagedPoolUsage,PagefileUsage,PeakPagefileUsage,PrivateUsage;
    }
    [DllImport("kernel32.dll")]static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll",SetLastError=true)]static extern bool GetProcessTimes(
        IntPtr process,out ulong created,out ulong exited,out ulong kernel,out ulong user);
    [DllImport("kernel32.dll",SetLastError=true)]static extern bool QueryProcessCycleTime(IntPtr process,out ulong cycles);
    [DllImport("kernel32.dll",SetLastError=true)]static extern bool K32GetProcessMemoryInfo(
        IntPtr process,ref MemoryCountersEx info,uint size);
    [DllImport("kernel32.dll",SetLastError=true)]static extern bool GetProcessHandleCount(IntPtr process,out uint count);

    static readonly uint Size=(uint)Marshal.SizeOf(typeof(MemoryCountersEx));
    internal long Ticks;
    internal ulong Cpu100ns,Cycles,RssBytes,PrivateBytes;
    internal uint Handles;

    internal static TrayCounters Read() {
        var now=new TrayCounters {Ticks=Stopwatch.GetTimestamp()};
        IntPtr process=GetCurrentProcess(); // Borrowed Windows pseudo-handle.
        ulong created,exited,kernel,user;
        var memory=new MemoryCountersEx {Size=Size};
        if(!GetProcessTimes(process,out created,out exited,out kernel,out user) ||
            !QueryProcessCycleTime(process,out now.Cycles) ||
            !K32GetProcessMemoryInfo(process,ref memory,Size) ||
            !GetProcessHandleCount(process,out now.Handles))
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        now.Cpu100ns=kernel+user;
        now.RssBytes=memory.WorkingSetSize.ToUInt64();
        now.PrivateBytes=memory.PrivateUsage.ToUInt64();
        return now;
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
        string stopPath=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"stop.request");
        var baseline=new TrayCounters();
        EventHandler poll=async delegate {
            if(busy || closing)return;
            busy=true;
            try {
                if(count>120 && File.Exists(stopPath)) { TrayBenchComplete=true;return; }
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
                        // The request may have arrived while the worker was
                        // collecting. Exclude this file check from tick latency.
                        if(count>120) {
                            elapsed.Stop();
                            if(File.Exists(stopPath)) { TrayBenchComplete=true;return; }
                            elapsed.Start();
                        }
                        output.Send(sample);
                        if(!output.Active || output.Sent!=before+1)throw new IOException("Send interrupted.");
                    } else if(frame>=-1)throw new IOException("Incomplete startup sequence.");
                }
                UpdateUI();
                Log(sample);
                elapsed.Stop();
                // Prime the native calls on warm-up three. The fourth marks
                // time zero. Each measured row is cumulative from that point.
                var current=frame>=-2?TrayCounters.Read():default(TrayCounters);
                if(!File.Exists(Path.Combine(DirectoryPath,"status.json")) ||
                    File.Exists(Path.Combine(DirectoryPath,"status.json.tmp")))
                    throw new IOException("Status update failed.");
                if(frame==-1) {
                    baseline=current;
                    csv.WriteLine("ms,coverage,packet,sent,tray,seq,elapsedUs,cpu100ns,cycles,rssBytes,privateBytes,handles");
                }
                if(frame>=0) {
                    long us=(long)((current.Ticks-baseline.Ticks)*(1000000.0/Stopwatch.Frequency));
                    csv.WriteLine(String.Format(CultureInfo.InvariantCulture,
                        "{0:F6},{1},{2},{3},{4},{5},{6},{7},{8},{9},{10},{11}",
                        elapsed.Elapsed.TotalMilliseconds,coverage,packet?1:0,output.Sent-before,inTray?1:0,
                        frame+1,us,checked(current.Cpu100ns-baseline.Cpu100ns),checked(current.Cycles-baseline.Cycles),
                        current.RssBytes,current.PrivateBytes,current.Handles));
                }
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
