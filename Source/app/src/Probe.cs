// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Threading;
using System.Web.Script.Serialization;
namespace CoolerSync {
class Probe {
    [STAThread]static int Main(string[] args) {
        English.Use();
        try{
            if(args.Length==2&&args[0]=="--replay"){Test.Replay(args[1]);return 0;}
            if(args.Length==1&&args[0]=="--tray"){
                System.Windows.Forms.Application.EnableVisualStyles();
                try{using(var ui=new Dashboard(false,false,null,true)){ui.ExerciseTray();}}
                finally{Art.Release();}
                Console.WriteLine("OK  Close, tray, restore, minimize, state retention and exit. No HID writes.");return 0;
            }
            if(args.Length==1&&args[0]=="--test"){Test.Run();return 0;}
            var js=new JavaScriptSerializer();
            if(args.Length==1&&args[0]=="--scan"){
                using(var probe=new WindowsData()){
                    probe.Sample(null);Thread.Sleep(1100);
                    Console.WriteLine(Dashboard.Report(probe.Sample(null)));
                }
                return 0;
            }
            using(var reader=new WindowsData()){
                reader.Sample(null);
                for(int i=0;i<4;i++){
                    Thread.Sleep(950);
                    var s=reader.Sample(null);
                    Console.WriteLine(js.Serialize(s));
                    if(args.Length==1&&args[0]=="--log")File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"readings.jsonl"),js.Serialize(s)+Environment.NewLine);
                    if(i==3)return s.Complete?0:3;
                }
            }return 1;
        }catch(Exception ex){Console.Error.WriteLine(ex);return 1;}
    }
}
}
