// Decompile functions containing the given addresses; writes <outdir>/<addr>.c
// Args: outdir addr1 addr2 ...
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import java.io.*;
public class DecompAt extends GhidraScript {
  @Override public void run() throws Exception {
    String[] a = getScriptArgs();
    File out = new File(a[0]); out.mkdirs();
    DecompInterface d = new DecompInterface(); d.openProgram(currentProgram);
    for (int i = 1; i < a.length; i++) {
      Address ad = toAddr(a[i]);
      Function f = getFunctionContaining(ad);
      if (f == null) { f = createFunction(ad, null); }
      if (f == null) { println("no function at " + a[i]); continue; }
      DecompileResults r = d.decompileFunction(f, 120, monitor);
      String c = r.decompileCompleted() ? r.getDecompiledFunction().getC() : ("// failed: " + r.getErrorMessage());
      try (PrintWriter w = new PrintWriter(new File(out, a[i] + ".c"))) {
        w.println("// " + f.getName() + " @ " + f.getEntryPoint()); w.print(c);
      }
    }
  }
}
