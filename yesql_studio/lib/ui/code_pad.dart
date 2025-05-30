import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/src/widgets/framework.dart';
import 'package:flutter_code_editor/flutter_code_editor.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/ui/button.dart';

import '../app/colors.dart';
import '../app/data_interop.dart';
import '../app/yesqlang.dart';
import '../riverpods/server_provider.dart';

class CodePad extends ConsumerStatefulWidget {
  final String code;
  const CodePad({required this.code});
  @override
  ConsumerState<ConsumerStatefulWidget> createState() => CodePadState(code);

}

class CodePadState extends ConsumerState<CodePad> {
  late CodeController codeController;
  CodePadState(String code) {
    codeController = CodeController(language: yesql, text: code);
  }
  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Container(
          decoration: const BoxDecoration(color: AppColors.backgroundPopup),
          padding: const EdgeInsets.all(8),
          child: Row(
            children: [
              Button(
                onPressed: () async {
                  String selection = codeController.code.text.substring(codeController.selection.baseOffset, codeController.selection.extentOffset);
                    debugPrint(selection);
                  String Result = await runRustClient(selection);
                  debugPrint(Result);
                  debugPrint(DataInterop.decodeRows(DataInterop.decodeData(Result)).toString());
                },
                variant: ButtonVariant.toolbarButton,
                width: 22,
                height: 22,
                icon: PhosphorIcon(
                  PhosphorIconsBold.play,
                  color: AppColors.green,
                  size: 22,
                ),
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

  Future<String> runRustClient(String code) async {
    try {
      var serv = ref.watch(serverProvider).server;
      final process = await Process.start('yesql_client', ["${serv!.host}:${serv.port}", "-r"]);

      process.stdin.writeln(code);
      await process.stdin.close();

      final output = await process.stdout.transform(utf8.decoder).join();
      final errors = await process.stderr.transform(utf8.decoder).join();

      if (errors.isNotEmpty) {
        return "Error:\n$errors";
      }

      return output;
    } catch (e) {
      return "Failed to run Rust client:\n$e";
    }
  }

}