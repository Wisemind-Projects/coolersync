// SPDX-License-Identifier: MPL-2.0
using System;
using System.Diagnostics;
using System.Globalization;

namespace CoolerSync {
    // Stand in for the hardware tree after the last Windows counter is sampled.
    public sealed class Preferences {}
    public sealed class Sample {
        public int? Cpu, Memory, Watts;
    }
    public partial class WindowsData {
        Sample NativeSample(DateTime start, int? cpu, int? ram, double? power, Preferences options, int channel) {
            return new Sample {Cpu=cpu, Memory=ram, Watts=(int?)power};
        }
        public void Dispose() {}
    }

    static class Measure {
        static string Field(int? value) {
            return value.HasValue ? value.Value.ToString(CultureInfo.InvariantCulture) : "-";
        }
        static int Main() {
            using (var reader = new WindowsData()) {
                var options = new Preferences();
                var watch = new Stopwatch();
                while (Console.ReadLine() == "poll") {
                    watch.Restart();
                    var row = reader.Sample(options, 0);
                    watch.Stop();
                    Console.WriteLine("{0} {1} {2} {3}",
                        watch.Elapsed.TotalMilliseconds.ToString("F6", CultureInfo.InvariantCulture),
                        Field(row.Cpu), Field(row.Memory), Field(row.Watts));
                }
            }
            return 0;
        }
    }
}
