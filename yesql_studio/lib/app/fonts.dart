import 'package:flutter/material.dart';

import 'colors.dart';

class AppFonts {
  static TextStyle title = TextStyle(fontFamily: "SpaceGrotesk", fontWeight: FontWeight.w300, color: AppColors.green, fontSize: 36);
  static TextStyle toolbarTitle = TextStyle(fontFamily: "SpaceGrotesk", fontWeight: FontWeight.bold , color: AppColors.darkGreen, fontSize: 22);
  static TextStyle subtitle = TextStyle(fontFamily: "SpaceGrotesk", fontWeight: FontWeight.w600, color: AppColors.orange, fontSize: 24);
  static TextStyle paneTitle = TextStyle(fontFamily: "SpaceGrotesk", fontWeight: FontWeight.w600, color: AppColors.orange, fontSize: 18);
  static TextStyle text = TextStyle(fontFamily: "InterTight", fontWeight: FontWeight.normal, color: AppColors.dark, fontSize: 16);
  static TextStyle code = TextStyle(fontFamily: "FiraCode", fontWeight: FontWeight.normal, color: AppColors.black, fontSize: 16);
  static TextStyle note = TextStyle(fontFamily: "FiraCode", fontWeight: FontWeight.normal, color: AppColors.disabled, fontStyle: FontStyle.italic, fontSize: 16);
  static TextStyle info = TextStyle(fontFamily: "FiraCode", fontWeight: FontWeight.normal, color: AppColors.disabled, fontSize: 14);
}