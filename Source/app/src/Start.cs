// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Drawing;
using System.Windows.Forms;
using System.Threading;
[assembly:System.Reflection.AssemblyTitle("CoolerSync")]
[assembly:System.Reflection.AssemblyProduct("CoolerSync")]
[assembly:System.Reflection.AssemblyDescription("Independent hardware monitor and USB display")]
[assembly:System.Reflection.AssemblyVersion("1.0.0.1")]
[assembly:System.Reflection.AssemblyCompany("Wisemind Projects")]
namespace CoolerSync {
internal static class Start {
    // Share the device lock with earlier dashboards, but only restore CoolerSync windows.
    const string Name=@"Local\HuskyDireto_Desktop_8666",EventName=@"Local\CoolerSync_Show_8666";
    [STAThread]static int Main(string[] args){
        English.Use();
        UIStrings.Load();
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        try{
            bool toTray=Array.IndexOf(args,"--tray")>=0;
            bool systemFan=Array.IndexOf(args,"--system")>=0;
            bool send=Array.IndexOf(args,"--send")>=0 && Array.TrueForAll(args,x=>x=="--tray"||x=="--system"||x=="--send");
            if(Array.TrueForAll(args,x=>x=="--tray"||x=="--system"||x=="--send"))
                send=Preferences.Load().AutoSend??send;
            else send=false;
            bool created;
            using(var only=new Mutex(true,Name,out created)){
                if(!created){
                    if(toTray)return 0;
                    EventWaitHandle old;
                    if(EventWaitHandle.TryOpenExisting(EventName,out old)){using(old)old.Set();return 0;}
                    MessageBox.Show(UIStrings.Get("Another dashboard is running. Exit it from the system tray before starting CoolerSync."),"CoolerSync");return 2;
                }
                using(var installLock=new Mutex(false,@"Local\CoolerSync_Desktop_8666"))
                using(var restore=new EventWaitHandle(false,EventResetMode.AutoReset,EventName))
                using(var ui=new Dashboard(send,true,restore,false,systemFan)){
                    if(toTray)ui.Shown+=delegate{ui.BeginInvoke((Action)delegate{ui.Close();});};
                    Application.Run(ui);return 0;
                }
            }
        }finally{Art.Release();}
    }
}
}
