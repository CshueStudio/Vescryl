// SPDX-License-Identifier: MPL-2.0
import vescryl.MaterialRules;
import java.util.*;

public class MaterialRulesTest {
    public static void main(String[] args) {
        var rules=new MaterialRules(List.of("block.1=stone oak_log:axis=x,z",
            "block.2=sample:stone:level=1:lit=true sample:oak_log:axis=y",
            "block.3=sample:stone:level=10", "block.4=sample:stone",
            "block.65535=minecraft:diamond_block", "block.7=sample:slab:bad"));
        assert rules.resolve("minecraft:stone",Map.of())==1;
        assert rules.resolve("sample:stone",Map.of("level","1","lit","true"))==2;
        assert rules.resolve("sample:stone",Map.of("level","10","lit","true"))==3;
        assert rules.resolve("sample:stone",Map.of("max_level","1","lit","true"))==4;
        assert rules.resolve("sample:stone",Map.of("level","1"))==4;
        assert rules.resolve("other:stone",Map.of())==0;
        assert rules.resolve("minecraft:oak_log",Map.of("axis","z"))==1;
        assert rules.resolve("sample:oak_log",Map.of("axis","x"))==0;
        assert rules.resolve("sample:slab",Map.of())==0;
        assert rules.resolve("minecraft:diamond_block",Map.of())==65535;
        System.out.println("Material rules OK");
    }
}
