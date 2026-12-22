import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import jdk.internal.org.objectweb.asm.*;
import jdk.internal.org.objectweb.asm.Type;

/**
 * Runs every method of every script class on a real Java machine, with the engine played by
 * dice, and writes down what each run asked of the engine and what it was told. The script
 * machine of the game is checked against the record.
 *
 * The work can be shared: part p of n takes every n-th class. With "nulls" the engine also
 * answers with nothing at all now and then.
 *
 * javac --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED -d out ScriptTrace.java
 * java -XX:+UnlockDiagnosticVMOptions -XX:-BytecodeVerificationRemote
 *     --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED -cp out ScriptTrace
 *     (folder of classes) (file to write, "trace0.txt") [seed] [walks per class] [p] [n] [nulls]
 *
 * Then, with SCRIPT_TRACE naming the folder of the records and GAME_DATA the game's:
 * cargo test --release -p re_codex --lib scripts_ask -- --ignored --nocapture
 */
public class ScriptTrace {
    static final class Stop extends Error {
        Stop() { super("stop", null, false, false); }
    }

    static final int CALL_LIMIT = 300;
    static PrintWriter out;
    static Random dice;
    static List<Integer> ints = new ArrayList<>();
    static List<String> texts = new ArrayList<>();
    static Field guid;
    static int calls;
    static boolean firstObject;
    static StringBuilder record;
    static ClassLoader scripts;
    static Object chronicle;
    static String chronicleName;
    static sun.misc.Unsafe unsafe;
    static boolean nulls;

    // What the changed classes call.

    public static double random() {
        double value = dice.nextInt(1 << 20) / (double) (1 << 20);
        record.append("N\trandom\t").append(Long.toHexString(Double.doubleToRawLongBits(value))).append('\n');
        if (++calls > CALL_LIMIT) throw new Stop();
        return value;
    }

    public static int newGuid() {
        boolean first = firstObject;
        firstObject = false;
        return first ? 1000 : 0;
    }

    public static Object call(String name, String returns, Object self, Object[] args) {
        if (++calls > CALL_LIMIT) throw new Stop();
        StringBuilder line = new StringBuilder("C\t").append(name).append('\t');
        if (self != null) line.append("I").append(guidOf(self)).append(' ');
        for (Object arg : args) line.append(text(arg)).append(' ');
        Object value = pick(returns);
        line.append('\t').append(returns.equals("V") ? "V" : text(value)).append('\n');
        record.append(line);
        return value;
    }

    static int guidOf(Object thing) {
        try {
            return guid.getInt(thing);
        } catch (ReflectiveOperationException | IllegalArgumentException e) {
            return 0;
        }
    }

    static Object pick(String type) {
        switch (type) {
            case "V": return null;
            case "Z": return dice.nextBoolean();
            case "I": return dice.nextInt(3) > 0 ? Integer.valueOf(dice.nextInt(4)) : ints.get(dice.nextInt(ints.size()));
            case "F": return new float[] {0f, 1f, -1f, 0.5f, 100f, 37.25f, 1000f}[dice.nextInt(7)];
            case "[F": return nulls && dice.nextInt(12) == 0 ? null
                : new float[] {dice.nextInt(200) - 100, dice.nextInt(200) - 100, dice.nextInt(50)};
            case "Ljava/lang/String;": return texts.get(dice.nextInt(texts.size()));
            case "J": return (long) dice.nextInt(100);
            case "D": return (double) dice.nextInt(100);
            case "Ljava/lang/Object;": return chronicle;
            default: return type.startsWith("L") ? bare(type.substring(1, type.length() - 1), dice.nextInt(40) + 1) : null;
        }
    }

    /** An object nobody has constructed, with a guid if it is of a kind that has one. */
    static Object bare(String name, int number) {
        try {
            Class<?> type = scripts.loadClass(name);
            Object made = unsafe.allocateInstance(type);
            if (guid.getDeclaringClass().isInstance(made)) guid.setInt(made, number);
            return made;
        } catch (ReflectiveOperationException e) {
            return null;
        }
    }

    static String text(Object value) {
        if (value == null) return "0";
        if (value instanceof Boolean b) return "I" + (b ? 1 : 0);
        if (value instanceof Integer i) return "I" + i;
        if (value instanceof Float f) return "F" + Integer.toHexString(Float.floatToIntBits(f));
        if (value instanceof Long l) return "J" + l;
        if (value instanceof Double d) return "D" + Long.toHexString(Double.doubleToRawLongBits(d));
        if (value instanceof String s) {
            StringBuilder hex = new StringBuilder("S");
            for (byte b : s.getBytes(StandardCharsets.UTF_8)) hex.append(String.format("%02x", b));
            return hex.toString();
        }
        if (value instanceof float[] a) {
            StringBuilder all = new StringBuilder("A");
            for (int i = 0; i < a.length; i++) all.append(i == 0 ? "" : ",").append(Integer.toHexString(Float.floatToIntBits(a[i])));
            return all.toString();
        }
        return "O" + value.getClass().getName() + (guid.getDeclaringClass().isInstance(value) ? ":" + guidOf(value) : "");
    }

    /** Sends calls of the engine and rolls of the dice here. */
    static byte[] change(byte[] bytes) {
        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        reader.accept(new ClassVisitor(Opcodes.ASM8, writer) {
            String owner;

            @Override
            public void visit(int version, int access, String name, String sig, String sup, String[] itf) {
                owner = name;
                super.visit(version, access, name, sig, sup, itf);
            }

            @Override
            public MethodVisitor visitMethod(int access, String name, String desc, String sig, String[] ex) {
                boolean engine = (access & Opcodes.ACC_NATIVE) != 0;
                MethodVisitor to = super.visitMethod(access & ~Opcodes.ACC_NATIVE, name, desc, sig, ex);
                if (engine) {
                    engineBody(to, owner + "." + name + desc, desc, (access & Opcodes.ACC_STATIC) != 0);
                    return null;
                }
                return new MethodVisitor(Opcodes.ASM8, to) {
                    @Override
                    public void visitMethodInsn(int op, String in, String called, String d, boolean itf) {
                        if (in.equals("java/lang/Math") && called.equals("random")) {
                            super.visitMethodInsn(op, "ScriptTrace", "random", d, false);
                            return;
                        }
                        super.visitMethodInsn(op, in, called, d, itf);
                        if (owner.equals("Codex") && in.equals("java/lang/Object") && called.equals("<init>")) {
                            super.visitVarInsn(Opcodes.ALOAD, 0);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC, "ScriptTrace", "newGuid", "()I", false);
                            super.visitFieldInsn(Opcodes.PUTFIELD, "Codex", "guid", "I");
                        }
                    }
                };
            }
        }, ClassReader.SKIP_DEBUG);
        return writer.toByteArray();
    }

    static void engineBody(MethodVisitor to, String id, String desc, boolean fixed) {
        Type[] args = Type.getArgumentTypes(desc);
        Type returns = Type.getReturnType(desc);
        to.visitCode();
        to.visitLdcInsn(id);
        to.visitLdcInsn(returns.getDescriptor());
        if (fixed) to.visitInsn(Opcodes.ACONST_NULL);
        else to.visitVarInsn(Opcodes.ALOAD, 0);
        to.visitIntInsn(Opcodes.BIPUSH, args.length);
        to.visitTypeInsn(Opcodes.ANEWARRAY, "java/lang/Object");
        int local = fixed ? 0 : 1;
        for (int i = 0; i < args.length; i++) {
            to.visitInsn(Opcodes.DUP);
            to.visitIntInsn(Opcodes.BIPUSH, i);
            to.visitVarInsn(args[i].getOpcode(Opcodes.ILOAD), local);
            String box = box(args[i]);
            if (box != null)
                to.visitMethodInsn(Opcodes.INVOKESTATIC, box, "valueOf", "(" + args[i].getDescriptor() + ")L" + box + ";", false);
            to.visitInsn(Opcodes.AASTORE);
            local += args[i].getSize();
        }
        to.visitMethodInsn(Opcodes.INVOKESTATIC, "ScriptTrace", "call",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;", false);
        String box = box(returns);
        if (returns.getSort() == Type.VOID) {
            to.visitInsn(Opcodes.RETURN);
        } else if (box != null) {
            to.visitTypeInsn(Opcodes.CHECKCAST, box);
            to.visitMethodInsn(Opcodes.INVOKEVIRTUAL, box, returns.getClassName() + "Value", "()" + returns.getDescriptor(), false);
            to.visitInsn(returns.getOpcode(Opcodes.IRETURN));
        } else {
            to.visitTypeInsn(Opcodes.CHECKCAST, returns.getInternalName());
            to.visitInsn(Opcodes.ARETURN);
        }
        to.visitMaxs(0, 0);
        to.visitEnd();
    }

    static String box(Type type) {
        switch (type.getSort()) {
            case Type.BOOLEAN: return "java/lang/Boolean";
            case Type.INT: return "java/lang/Integer";
            case Type.FLOAT: return "java/lang/Float";
            case Type.LONG: return "java/lang/Long";
            case Type.DOUBLE: return "java/lang/Double";
            default: return null;
        }
    }

    static final class Scripts extends ClassLoader {
        final Map<String, byte[]> all;

        Scripts(Map<String, byte[]> all) {
            super(ScriptTrace.class.getClassLoader());
            this.all = all;
        }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            byte[] bytes = all.get(name);
            if (bytes == null) throw new ClassNotFoundException(name);
            return defineClass(name, bytes, 0, bytes.length);
        }
    }

    /** The numbers and words a class deals in, and how many cases its methods tell apart. */
    static Map<String, List<Integer>> look(byte[] bytes) {
        chronicleName = null;
        Set<Integer> numbers = new TreeSet<>(List.of(-1, 0, 1, 2, 3, 4, 5, 1000));
        Set<String> words = new TreeSet<>(List.of("alpha", "Beta", "", "12"));
        Map<String, List<Integer>> cases = new HashMap<>();
        new ClassReader(bytes).accept(new ClassVisitor(Opcodes.ASM8) {
            @Override
            public MethodVisitor visitMethod(int access, String name, String desc, String sig, String[] ex) {
                Set<Integer> told = new TreeSet<>();
                cases.put(name + desc, new ArrayList<>());
                return new MethodVisitor(Opcodes.ASM8) {
                    void number(int n) { if (numbers.size() < 80) numbers.add(n); }

                    @Override public void visitIntInsn(int op, int n) {
                        if (op != Opcodes.NEWARRAY) { number(n); told.add(n); }
                    }
                    @Override public void visitInsn(int op) {
                        if (op >= Opcodes.ICONST_0 && op <= Opcodes.ICONST_5) told.add(op - Opcodes.ICONST_0);
                    }
                    @Override public void visitLdcInsn(Object value) {
                        if (value instanceof Integer i) { number(i); told.add(i); }
                        if (value instanceof String s && words.size() < 40) words.add(s);
                    }
                    @Override public void visitTypeInsn(int op, String type) {
                        if (op == Opcodes.CHECKCAST && type.endsWith("Chronicle")) chronicleName = type;
                    }
                    @Override public void visitTableSwitchInsn(int min, int max, Label d, Label... l) {
                        for (int i = min; i <= max; i++) { number(i); told.add(i); }
                    }
                    @Override public void visitLookupSwitchInsn(Label d, int[] keys, Label[] l) {
                        for (int k : keys) { number(k); told.add(k); }
                    }
                    @Override public void visitEnd() { cases.get(name + desc).addAll(told); }
                };
            }
        }, ClassReader.SKIP_DEBUG);
        ints = new ArrayList<>(numbers);
        texts = new ArrayList<>(words);
        if (nulls) texts.add(null);
        return cases;
    }

    static Object[] arguments(Class<?>[] types, Integer told) {
        Object[] args = new Object[types.length];
        for (int i = 0; i < types.length; i++) {
            args[i] = pick(types[i].isArray() || !types[i].isPrimitive() ? Type.getDescriptor(types[i]) : Type.getDescriptor(types[i]));
            if (told != null && types[i] == int.class && dice.nextInt(3) > 0) args[i] = told;
        }
        return args;
    }

    static boolean run(Executable what, Object self, Object[] args, Object[] made) {
        String id = what instanceof Constructor<?> c ? "<init>" + Type.getConstructorDescriptor(c)
            : what.getName() + Type.getMethodDescriptor((Method) what);
        record.append("M\t").append(id).append('\t');
        for (Object arg : args) record.append(text(arg)).append(' ');
        record.append('\n');
        calls = 0;
        String end;
        try {
            what.setAccessible(true);
            if (what instanceof Constructor<?> c) {
                made[0] = c.newInstance(args);
                end = "R\tV";
            } else {
                Method m = (Method) what;
                Object value = m.invoke(self, args);
                end = "R\t" + (m.getReturnType() == void.class ? "V" : text(value));
            }
        } catch (InvocationTargetException e) {
            Throwable why = e.getCause();
            if (why instanceof ExceptionInInitializerError i) why = i.getCause();
            end = why instanceof Stop ? "L" : "X\t" + why.getClass().getSimpleName();
        } catch (ReflectiveOperationException e) {
            end = "X\t" + e.getClass().getSimpleName();
        }
        record.append(end).append('\n');
        return end.startsWith("R");
    }

    static void one(Map<String, byte[]> all, String name, long seed, Integer told, String method, int steps) throws Exception {
        record = new StringBuilder("T\t").append(name).append('\n');
        dice = new Random(seed);
        firstObject = true;
        Class<?> type = new Scripts(all).loadClass(name);
        guid = type.getClassLoader().loadClass("Codex").getDeclaredField("guid");
        guid.setAccessible(true);
        scripts = type.getClassLoader();
        chronicle = chronicleName == null ? null : bare(chronicleName, 77);
        Constructor<?>[] makers = type.getDeclaredConstructors();
        Arrays.sort(makers, Comparator.comparing(Type::getConstructorDescriptor));
        Object[] made = new Object[1];
        if (makers.length == 0 || Modifier.isAbstract(type.getModifiers())) return;
        Constructor<?> maker = makers[dice.nextInt(makers.length)];
        if (run(maker, null, arguments(maker.getParameterTypes(), null), made)) {
            List<Method> methods = new ArrayList<>();
            for (Method m : type.getDeclaredMethods())
                if (all.containsKey(name) && !engineMethods.contains(name + "." + m.getName() + Type.getMethodDescriptor(m)))
                    methods.add(m);
            methods.sort(Comparator.comparing(m -> m.getName() + Type.getMethodDescriptor(m)));
            if (method != null) methods.removeIf(m -> !(m.getName() + Type.getMethodDescriptor(m)).equals(method));
            for (int i = 0; i < steps && !methods.isEmpty(); i++) {
                Method m = methods.get(dice.nextInt(methods.size()));
                if (!run(m, made[0], arguments(m.getParameterTypes(), told), null)) break;
            }
        }
        out.print(record);
    }

    static final Set<String> engineMethods = new HashSet<>();

    public static void main(String[] args) throws Exception {
        Map<String, byte[]> plain = new TreeMap<>(), all = new HashMap<>();
        try (DirectoryStream<Path> files = Files.newDirectoryStream(Path.of(args[0]), "*.class")) {
            for (Path file : files) {
                byte[] bytes = Files.readAllBytes(file);
                String name = new ClassReader(bytes).getClassName();
                plain.put(name, bytes);
                all.put(name, change(bytes));
                new ClassReader(bytes).accept(new ClassVisitor(Opcodes.ASM8) {
                    @Override
                    public MethodVisitor visitMethod(int access, String m, String desc, String sig, String[] ex) {
                        if ((access & Opcodes.ACC_NATIVE) != 0) engineMethods.add(name + "." + m + desc);
                        return null;
                    }
                }, 0);
            }
        }
        Field only = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        only.setAccessible(true);
        unsafe = (sun.misc.Unsafe) only.get(null);
        int part = args.length > 4 ? Integer.parseInt(args[4]) : 0, parts = args.length > 5 ? Integer.parseInt(args[5]) : 1;
        nulls = args.length > 6 && args[6].equals("nulls");
        int number = 0;
        long seed = args.length > 2 ? Long.parseLong(args[2]) : 1;
        int walks = args.length > 3 ? Integer.parseInt(args[3]) : 12;
        int runs = 0, failed = 0;
        try (PrintWriter to = new PrintWriter(new BufferedWriter(new FileWriter(args[1], StandardCharsets.UTF_8), 1 << 20))) {
            out = to;
            for (Map.Entry<String, byte[]> entry : plain.entrySet()) {
                if (number++ % parts != part) continue;
                String name = entry.getKey();
                Map<String, List<Integer>> cases = look(entry.getValue());
                try {
                    for (Map.Entry<String, List<Integer>> method : new TreeMap<>(cases).entrySet()) {
                        if (method.getKey().startsWith("<") || engineMethods.contains(name + "." + method.getKey())) continue;
                        List<Integer> told = method.getValue();
                        int times = Math.max(5, method.getKey().contains("I") ? Math.min(told.size(), 80) * 3 : 5);
                        for (int i = 0; i < times; i++, runs++)
                            one(all, name, seed * 1_000_003 + runs, told.isEmpty() ? null : told.get(i % told.size()), method.getKey(), 1);
                    }
                    for (int i = 0; i < walks; i++, runs++) one(all, name, seed * 1_000_003 + runs, null, null, 20);
                } catch (Throwable e) {
                    failed++;
                    System.out.println("not run: " + name + ": " + e);
                }
            }
        }
        System.out.println("classes " + plain.size() + ", runs " + runs + ", failed " + failed);
    }
}
