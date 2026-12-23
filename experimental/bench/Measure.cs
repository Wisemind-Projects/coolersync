// SPDX-License-Identifier: MPL-2.0
using System;
using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;

[assembly:DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
namespace CoolerSync {
    static class Measure {
        static string Field(int? value) {
            return value.HasValue ? value.Value.ToString(CultureInfo.InvariantCulture) : "-";
        }
        static int Main(string[] args) {
            using (var reader = new WindowsCounters(Array.IndexOf(args, "--wmi") < 0)) {
                var watch = new Stopwatch();
                while (Console.ReadLine() == "poll") {
                    watch.Restart();
                    var row = reader.Poll();
                    var watts = (int?)row.Watts;
                    watch.Stop();
                    Console.WriteLine("{0} {1} {2} {3} {4}",
                        watch.Elapsed.TotalMilliseconds.ToString("F6", CultureInfo.InvariantCulture),
                        Field(row.Cpu), Field(row.Memory), Field(watts), reader.LastWasPdh ? "PDH" : "WMI");
                }
            }
            return 0;
        }
    }
}
