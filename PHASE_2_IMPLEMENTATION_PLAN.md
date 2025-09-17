# Phase 2 Implementation Plan: Core Parsing Engine

## Executive Summary

This document outlines the detailed implementation plan for Week 2 of the Claude Code Project Index Rust rewrite. The focus is on building the **core parsing engine** with tree-sitter integration, achieving **20-50x performance improvement** over the Python implementation.

**Timeline**: 14 days  
**Goal**: Parse 1000+ files in <750ms with multi-language support  
**Approach**: Iterative MVP delivery with continuous validation

## Implementation Strategy

### Core Principle: Iterative MVP

Rather than building all features at once, we'll deliver a **working MVP in 5 days** that provides immediate value, then expand to full language support and advanced features.

```
Days 1-5:  MVP with Rust parser only → Working indexer
Days 6-8:  Add Python, TypeScript, Go → Multi-language support  
Days 9-11: Compression, call graphs → Advanced features
Days 12-14: Integration, optimization → Production ready
```

## Phase 1: MVP Delivery (Days 1-5)

### Day 1: Parser Trait Architecture

**Goal**: Define the foundation that all language parsers will implement

#### Tasks:
1. **Create trait definition** (`crates/index-core/src/parser/mod.rs`)
   ```rust
   pub trait LanguageParser: Send + Sync {
       fn parse(&self, content: &str) -> Result<ParsedFile>;
       fn extract_signatures(&self) -> Vec<Signature>;
       fn build_call_graph(&self) -> CallGraph;
   }
   ```

2. **Define core data structures**
   ```rust
   pub struct ParsedFile {
       pub path: PathBuf,
       pub language: Language,
       pub functions: Vec<FunctionInfo>,
       pub classes: Vec<ClassInfo>,
       pub imports: Vec<ImportInfo>,
       pub exports: Vec<ExportInfo>,
   }
   
   pub struct FunctionInfo {
       pub name: String,
       pub line_start: usize,
       pub line_end: usize,
       pub signature: String,
       pub doc_comment: Option<String>,
       pub complexity: usize,
   }
   ```

3. **Set up error handling**
   ```rust
   #[derive(Debug, thiserror::Error)]
   pub enum ParseError {
       #[error("Syntax error at line {line}: {message}")]
       SyntaxError { line: usize, message: String },
       #[error("Unsupported language feature: {0}")]
       UnsupportedFeature(String),
       #[error("File too large: {0} bytes")]
       FileTooLarge(usize),
   }
   ```

**Validation**: Trait compiles and is ergonomic to implement

### Day 2: Tree-sitter Integration

**Goal**: Set up tree-sitter infrastructure for parsing

#### Tasks:
1. **Add dependencies to `Cargo.toml`**
   ```toml
   [dependencies]
   tree-sitter = "0.20"
   tree-sitter-rust = "0.20"
   tree-sitter-python = "0.20"
   tree-sitter-typescript = "0.20"
   tree-sitter-go = "0.20"
   ```

2. **Create safe wrapper for tree-sitter**
   ```rust
   pub struct TreeSitterParser {
       parser: Parser,
       language: Language,
       queries: CompiledQueries,
   }
   
   impl TreeSitterParser {
       pub fn parse_safe(&self, content: &str) -> Result<Tree> {
           // Handle C bindings safely
           // Add timeout protection
           // Validate UTF-8
       }
   }
   ```

3. **Write tree-sitter queries**
   ```scheme
   ; Function definitions
   (function_item
     name: (identifier) @function.name
     parameters: (parameters) @function.params
     body: (block) @function.body)
   
   ; Struct definitions  
   (struct_item
     name: (type_identifier) @struct.name
     body: (field_declaration_list) @struct.fields)
   ```

**Validation**: Successfully parse a simple Rust file

### Day 3: Rust Parser Implementation

**Goal**: Complete Rust language parser with all features

#### Tasks:
1. **Implement LanguageParser for Rust**
   ```rust
   pub struct RustParser {
       tree_sitter: TreeSitterParser,
   }
   
   impl LanguageParser for RustParser {
       fn parse(&self, content: &str) -> Result<ParsedFile> {
           let tree = self.tree_sitter.parse_safe(content)?;
           let mut functions = Vec::new();
           let mut classes = Vec::new();
           
           // Extract functions, structs, traits, impls
           // Handle generics, lifetimes, macros
           // Parse doc comments
           
           Ok(ParsedFile { functions, classes, ... })
       }
   }
   ```

2. **Handle Rust-specific features**
   - Impl blocks and trait implementations
   - Generic parameters and lifetime annotations
   - Macro definitions and invocations
   - Unsafe blocks (for security analysis)
   - Module structure and visibility

3. **Extract semantic information**
   - Function signatures with types
   - Struct fields and methods
   - Trait definitions and implementations
   - Import and export analysis

**Validation**: Parse our own codebase correctly

### Day 4: JSON Output & Testing

**Goal**: Generate compatible PROJECT_INDEX.json and validate correctness

#### Tasks:
1. **Implement JSON serialization**
   ```rust
   impl ProjectIndex {
       pub fn to_json(&self) -> Result<String> {
           // Match Python format exactly
           // Ensure deterministic output (sorted keys)
           // Handle size constraints
           let json = serde_json::to_string_pretty(&self)?;
           Ok(json)
       }
   }
   ```

2. **Create comprehensive unit tests**
   ```rust
   #[cfg(test)]
   mod tests {
       #[test]
       fn test_parse_function() {
           let code = r#"
               /// Adds two numbers
               pub fn add(a: i32, b: i32) -> i32 {
                   a + b
               }
           "#;
           let parser = RustParser::new();
           let result = parser.parse(code).unwrap();
           assert_eq!(result.functions.len(), 1);
           assert_eq!(result.functions[0].name, "add");
       }
   }
   ```

3. **Compatibility validation**
   - Compare output with Python-generated indexes
   - Ensure all required fields present
   - Validate JSON schema compliance

**Validation**: Output matches Python format, tests pass

### Day 5: Rayon Parallelization

**Goal**: Add parallel processing to meet performance targets

#### Tasks:
1. **Implement parallel file discovery**
   ```rust
   use rayon::prelude::*;
   use walkdir::WalkDir;
   
   pub fn discover_files(root: &Path) -> Vec<PathBuf> {
       WalkDir::new(root)
           .into_iter()
           .par_bridge()
           .filter_map(|e| e.ok())
           .filter(|e| is_source_file(e.path()))
           .map(|e| e.path().to_owned())
           .collect()
   }
   ```

2. **Parallel parsing pipeline**
   ```rust
   pub fn parse_project(files: Vec<PathBuf>) -> Result<ProjectIndex> {
       let results: Vec<ParsedFile> = files
           .par_iter()
           .map(|file| {
               let content = fs::read_to_string(file)?;
               let parser = select_parser(file)?;
               parser.parse(&content)
           })
           .collect::<Result<Vec<_>>>()?;
       
       Ok(ProjectIndex::from_parsed_files(results))
   }
   ```

3. **Performance optimization**
   - Chunk size tuning (~100 files per thread)
   - Thread pool configuration
   - Memory pooling for allocations

**Validation**: Parse 1000 files in <750ms

## Phase 2: Full Feature Set (Days 6-11)

### Days 6-8: Additional Language Parsers

#### Day 6: Python Parser
**Goal**: Support Python projects for migration validation

Tasks:
- Implement tree-sitter-python integration
- Extract functions, classes, decorators
- Handle async/await, type hints
- Parse docstrings and comments
- Support multiple Python versions (3.8+)

#### Day 7: TypeScript/JavaScript Parser
**Goal**: Support modern web projects

Tasks:
- Implement tree-sitter-typescript/javascript
- Handle both TS and JS with single parser
- Extract React components, hooks
- Parse JSX/TSX syntax
- Support various module systems (ESM, CommonJS)

#### Day 8: Go Parser
**Goal**: Support Go backend services

Tasks:
- Implement tree-sitter-go integration
- Extract functions, methods, interfaces
- Handle goroutines and channels
- Parse struct tags for JSON/DB mappings
- Support build tags and conditional compilation

### Days 9-11: Advanced Features

#### Day 9: Compression Pipeline
**Goal**: Keep index under 40KB for large projects

Tasks:
- Implement multi-strategy compression
- Priority-based information retention
- Iterative size reduction
- Semantic preservation validation

#### Day 10: Call Graph Analysis
**Goal**: Understand code relationships

Tasks:
- Trace function calls across files
- Build dependency graph with petgraph
- Identify entry points and dead code
- Calculate complexity metrics
- Detect circular dependencies

#### Day 11: Performance Optimization
**Goal**: Achieve target performance metrics

Tasks:
- Profile with flamegraph
- Implement caching for parsed files
- Use SIMD for string operations
- Optimize regex with aho-corasick
- Memory pool implementation

## Phase 3: Integration & Polish (Days 12-14)

### Day 12: Error Handling & Recovery

**Goal**: Production-grade reliability

Tasks:
- Graceful handling of malformed files
- Partial index generation on failures
- Clear error messages with context
- Recovery suggestions
- Comprehensive logging with tracing

### Day 13: Integration Testing

**Goal**: Validate against real projects

Test Matrix:
| Project Type | Files | Target Time | Language Mix |
|-------------|-------|-------------|--------------|
| Small | 100 | <100ms | Rust only |
| Medium | 1000 | <750ms | Python + JS |
| Large | 5000 | <2s | Mixed |
| Enterprise | 20000 | <10s | All |

### Day 14: Migration Tools & Documentation

**Goal**: Smooth transition from Python

Tasks:
- Migration validation scripts
- Compatibility testing suite
- Performance comparison tools
- User documentation
- API documentation

## Success Metrics

### Performance Targets
- ✅ 100 files: <100ms
- ✅ 1000 files: <750ms
- ✅ 5000 files: <2s
- ✅ Memory: 50% reduction from Python

### Quality Metrics
- ✅ 100% backward compatibility
- ✅ 90%+ test coverage
- ✅ Zero security vulnerabilities
- ✅ <0.1% parse failure rate

### Delivery Milestones
- **Day 5**: MVP with Rust support
- **Day 8**: Multi-language support
- **Day 11**: Advanced features complete
- **Day 14**: Production ready

## Risk Management

### Technical Risks

| Risk | Probability | Impact | Mitigation |
|------|------------|--------|------------|
| Tree-sitter complexity | Medium | High | Start simple, iterate |
| Performance targets | Low | High | Profile early and often |
| Compatibility issues | Medium | High | Extensive testing |
| Memory usage | Low | Medium | Streaming for large files |

### Contingency Plans

1. **If tree-sitter fails**: Fall back to regex-based parsing
2. **If performance inadequate**: Hybrid approach with caching
3. **If compatibility breaks**: Implement compatibility shim
4. **If memory too high**: Process files in chunks

## Dependencies

### External Crates
```toml
[dependencies]
tree-sitter = "0.20"
tree-sitter-rust = "0.20"
tree-sitter-python = "0.20"
tree-sitter-typescript = "0.20"
tree-sitter-go = "0.20"
rayon = "1.8"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
thiserror = "1.0"
walkdir = "2.4"
petgraph = "0.6"
aho-corasick = "1.1"
```

### Development Tools
- cargo-flamegraph for profiling
- cargo-criterion for benchmarking
- cargo-tarpaulin for coverage
- valgrind for memory analysis

## Implementation Checklist

### Week 2 Deliverables
- [ ] Parser trait architecture
- [ ] Tree-sitter integration
- [ ] Rust parser implementation
- [ ] JSON output generation
- [ ] Rayon parallelization
- [ ] Python parser
- [ ] TypeScript/JavaScript parser
- [ ] Go parser
- [ ] Compression pipeline
- [ ] Call graph analysis
- [ ] Performance optimization
- [ ] Integration testing
- [ ] Migration tools
- [ ] Documentation

## Next Steps

After completing Week 2, we'll move to:
- **Week 3**: Guardian system with SurrealDB
- **Week 4**: Claude Code integration
- **Week 5**: Testing and validation
- **Week 6**: Distribution and release

---

*This plan is a living document and will be updated as implementation progresses.*