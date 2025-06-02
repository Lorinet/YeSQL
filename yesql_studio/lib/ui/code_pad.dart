import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:flutter/material.dart';
import 'package:flutter_code_editor/flutter_code_editor.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/ui/button.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../app/colors.dart';
import '../app/data_interop.dart';
import '../app/yesqlang.dart';
import '../data/data.dart';
import '../riverpods/database_query_provider.dart';

class CodePad extends ConsumerStatefulWidget {
  final String code;
  final Function(List<Signature>, List<List<Data>>) dataCallback;
  final String? filePath;

  const CodePad({
    super.key,
    required this.code,
    required this.dataCallback,
    this.filePath,
  });

  @override
  ConsumerState<ConsumerStatefulWidget> createState() => CodePadState();
}

class CodePadState extends ConsumerState<CodePad> {
  late CodeController codeController;
  final FToast ftoast = FToast();
  String? _currentFilePath; // holds the file path


  @override
  void initState() {
    super.initState();
    ftoast.init(context);
    debugPrint("CodePad INITSTATE");

    // initialize controller with widget.code and store the filePath
    codeController = CodeController(language: yesql, text: widget.code);
    _currentFilePath = widget.filePath;
  }

  @override
  void didUpdateWidget(covariant CodePad oldWidget) {
    super.didUpdateWidget(oldWidget);
    // update controller text if the initial code changes
    if (oldWidget.code != widget.code) {
      codeController.text = widget.code;
    }
    // update file path if it changes
    if (oldWidget.filePath != widget.filePath) {
      _currentFilePath = widget.filePath;
    }
  }


  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Container(
          decoration: const BoxDecoration(color: AppColors.backgroundPopup),
          padding: const EdgeInsets.all(6),
          child: Row(
            children: [
              Button(
                onPressed: () async {
                  try {
                    ref.read(databaseStateMessage.notifier).setQueryState("");
                    int a = codeController.selection.baseOffset;
                    int b = codeController.selection.extentOffset;
                    String selection = codeController.code.text.substring(
                      min(a, b),
                      max(a, b),
                    );
                    String? db = ref.read(selectedDatabase);
                    if (db != null) {
                      selection = "use_database \"$db\"\n$selection";
                    }
                    debugPrint(selection);
                    Data result = await ref.read(runQuery(selection).future);
                    var data = DataInterop.decodeRows(result);
                    widget.dataCallback(data.$1, data.$2);
                    ref.refresh(getTables);
                  } catch (err) {
                    ref
                        .read(databaseStateMessage.notifier)
                        .addQueryState(err.toString());
                  }
                },
                variant: ButtonVariant.toolbarButton,
                height: 32,
                width: 134,
                icon: PhosphorIcon(
                  PhosphorIconsBold.play,
                  color: AppColors.green,
                  size: 22,
                ),
                text: "Run selection",
              ),
              const WidgetSpacer(width: 6),
              Button(
                  onPressed: () async {
                    // --- Implement Save Logic Here ---
                    if (_currentFilePath == null || _currentFilePath!.isEmpty) {
                      ftoast.showToast(
                        child: Popup(
                          success: false,
                          text: "Cannot save: This tab is not associated with a file.",
                        ),
                      );
                      return;
                    }

                    try {
                      final File file = File(_currentFilePath!);
                      await file.writeAsString(codeController.text);
                      ftoast.showToast(
                        child: Popup(
                          success: true,
                          text: "File saved successfully!",
                        ),
                      );
                    } catch (e) {
                      ftoast.showToast(
                        child: Popup(
                          success: false,
                          text: "Failed to save file: $e",
                        ),
                      );
                    }
                    // --- End Save Logic ---
                  },
                  variant: ButtonVariant.toolbarButton,
                  height: 32,
                  width: 80,
                  icon: PhosphorIcon(
                    PhosphorIconsBold.floppyDisk,
                    color: AppColors.blue,
                    size: 22,
                  ),
                  text: "Save"
              ),
            ],
          ),
        ),
        Expanded(
          child: CodeTheme(
            data: CodeThemeData(styles: yesqlCodeTheme),
            child: SingleChildScrollView(
              child: CodeField(
                controller: codeController,
                textStyle: const TextStyle(
                  fontFamily: "FiraCode",
                  fontSize: 16,
                ),
                lineNumberStyle: GutterStyle(
                  textStyle: const TextStyle(
                    fontFamily: "FiraCode",
                    fontSize: 16,
                    height: 1.5,
                  ),
                ),
                wrap: true,
              ),
            ),
          ),
        ),
      ],
    );
  }
}