package com.benio.newfitness.utils

import com.benio.newfitness.data.db.entity.StepDataEntity
import com.benio.newfitness.data.db.entity.HeartRateDataEntity
import com.benio.newfitness.data.db.entity.OxygenDataEntity
import com.benio.newfitness.data.db.entity.StressDataEntity
import java.text.SimpleDateFormat
import java.util.*

object ActivityScoreUtil {
    /**h
     * 计算中高强度时间（单位：秒）
     *
     * 规则：
     * 1. 每分钟大于等于110步的时长
     * 2. 连续产生大于等于800步的时长
     * 3. 每分钟大于等于5大卡的时长
     * 4. 连续产生大于等于40大卡的时长
     *
     * 注意：满足任意规则的时间段都计入中高强度时间，重复时间段只计算一次
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @return 中高强度时间（秒）
     */
    fun calculateModerateVigorousIntensityTime(stepDataList: List<StepDataEntity>): Int {
        val periods = getModerateVigorousIntensityPeriods(stepDataList)
        return periods.sumOf { (it.end - it.start).toInt() }
    }

    /**
     * 获取中高强度时间段列表
     *
     * 规则：
     * 1. 每分钟大于等于110步的时长
     * 2. 连续产生大于等于800步的时长
     * 3. 每分钟大于等于5大卡的时长
     * 4. 连续产生大于等于40大卡的时长
     *
     * 注意：满足任意规则的时间段都计入中高强度时间，重复时间段只计算一次
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @return 中高强度时间段列表
     */
    fun getModerateVigorousIntensityPeriods(stepDataList: List<StepDataEntity>): List<TimeRange> {
        if (stepDataList.isEmpty()) {
            return emptyList()
        }

        // 用于存储每分钟的数据
        val minuteDataMap = mutableMapOf<Long, MinuteData>()

        // 遍历所有数据，按分钟聚合
        for (entity in stepDataList) {
            val startMinute = entity.start_time / 60  // 分钟时间戳
            val endMinute = entity.end_time / 60
            val duration = entity.end_time - entity.start_time  // 秒

            // 特殊处理长跨度数据（如戒指设备半小时甚至更久一条记录的情况）
            if (duration >= 1800) {
                // 如果总步数小于800，直接不计入中高强度活动（视为低强度背景活动）
                if (entity.step < 800) {
                    continue
                }

                // 统计时长分钟应该是步数/110，且不能超过记录总时长
                val activeMinutes = (entity.step / 110).toInt().coerceAtMost((duration / 60).toInt())
                if (activeMinutes <= 0) continue

                val avgStep = entity.step.toDouble() / activeMinutes
                val avgCalorie = (entity.calories ?: 0L).toDouble() / activeMinutes

                for (i in 0 until activeMinutes) {
                    val minute = startMinute + i
                    val minuteData = minuteDataMap.getOrPut(minute) { MinuteData(minute) }
                    minuteData.totalStep += avgStep.toLong()
                    minuteData.totalCalorie += avgCalorie.toLong()
                    minuteData.duration += 60
                }
                continue
            }

            // 如果开始和结束在同一分钟
            if (startMinute == endMinute) {
                val minuteData = minuteDataMap.getOrPut(startMinute) { MinuteData(startMinute) }
                minuteData.totalStep += entity.step
                minuteData.totalCalorie += (entity.calories ?: 0L)
                minuteData.duration += duration
            } else {
                // 跨分钟的情况，需要按比例分配
                val totalDuration = entity.end_time - entity.start_time
                val firstMinuteDuration = ((startMinute + 1) * 60) - entity.start_time
                val lastMinuteDuration = entity.end_time - (endMinute * 60)

                // 第一分钟
                val firstMinuteData = minuteDataMap.getOrPut(startMinute) { MinuteData(startMinute) }
                val firstRatio = firstMinuteDuration.toDouble() / totalDuration
                firstMinuteData.totalStep += (entity.step * firstRatio).toLong()
                firstMinuteData.totalCalorie += ((entity.calories ?: 0L) * firstRatio).toLong()
                firstMinuteData.duration += firstMinuteDuration.toInt()

                // 中间完整分钟
                for (minute in (startMinute + 1) until endMinute) {
                    val minuteData = minuteDataMap.getOrPut(minute) { MinuteData(minute) }
                    val ratio = 60.0 / totalDuration
                    minuteData.totalStep += (entity.step * ratio).toLong()
                    minuteData.totalCalorie += ((entity.calories ?: 0L) * ratio).toLong()
                    minuteData.duration += 60
                }

                // 最后一分钟
                val lastMinuteData = minuteDataMap.getOrPut(endMinute) { MinuteData(endMinute) }
                val lastRatio = lastMinuteDuration.toDouble() / totalDuration
                lastMinuteData.totalStep += (entity.step * lastRatio).toLong()
                lastMinuteData.totalCalorie += ((entity.calories ?: 0L) * lastRatio).toLong()
                lastMinuteData.duration += lastMinuteDuration.toInt()
            }
        }

        // 按时间排序
        val sortedMinutes = minuteDataMap.values.sortedBy { it.minute }

        // 使用时间段集合来避免重复计算
        val timeRanges = mutableSetOf<TimeRange>()

        // 规则1和3：每分钟大于等于110步或大于等于5大卡的时长
        for (minuteData in sortedMinutes) {
            val stepPerMinute = if (minuteData.duration > 0) {
                (minuteData.totalStep * 60.0 / minuteData.duration).toInt()
            } else {
                0
            }
            val caloriePerMinute = if (minuteData.duration > 0) {
                (minuteData.totalCalorie * 60.0 / minuteData.duration).toDouble()
            } else {
                0.0
            }

            // 满足规则1或规则3
            if (stepPerMinute >= 110 || caloriePerMinute >= 5.0) {
                val startTime = minuteData.minute * 60
                val endTime = startTime + minuteData.duration
                timeRanges.add(TimeRange(startTime, endTime))
            }
        }

        // 规则2：连续产生大于等于800步的时长
        var consecutiveStepStart: Long? = null
        var consecutiveStepSum = 0L
        var lastActiveStepMinute: Long? = null

        for (minuteData in sortedMinutes) {
            if (minuteData.totalStep > 0) {
                // 如果距离上一个活跃分钟超过5分钟，视为活动中断，重置累加器
                if (lastActiveStepMinute != null && minuteData.minute - lastActiveStepMinute > 5) {
                    consecutiveStepStart = null
                    consecutiveStepSum = 0L
                }

                if (consecutiveStepStart == null) {
                    consecutiveStepStart = minuteData.minute
                }
                consecutiveStepSum += minuteData.totalStep
                lastActiveStepMinute = minuteData.minute

                // 如果连续步数达到800步
                if (consecutiveStepSum >= 800) {
                    // 计算从开始到当前的时间
                    val startTime = consecutiveStepStart * 60
                    val endTime = (minuteData.minute + 1) * 60
                    timeRanges.add(TimeRange(startTime, endTime))

                    // 重置，继续查找下一段
                    consecutiveStepStart = null
                    consecutiveStepSum = 0L
                    lastActiveStepMinute = null
                }
            }
        }

        // 规则4：连续产生大于等于40大卡的时长
        var consecutiveCalorieStart: Long? = null
        var consecutiveCalorieSum = 0L
        var lastActiveCalorieMinute: Long? = null

        for (minuteData in sortedMinutes) {
            if (minuteData.totalCalorie > 0) {
                // 如果距离上一个活跃分钟超过5分钟，视为活动中断，重置累加器
                if (lastActiveCalorieMinute != null && minuteData.minute - lastActiveCalorieMinute > 5) {
                    consecutiveCalorieStart = null
                    consecutiveCalorieSum = 0L
                }

                if (consecutiveCalorieStart == null) {
                    consecutiveCalorieStart = minuteData.minute
                }
                consecutiveCalorieSum += minuteData.totalCalorie
                lastActiveCalorieMinute = minuteData.minute

                // 如果连续卡路里达到40大卡
                if (consecutiveCalorieSum >= 40) {
                    // 计算从开始到当前的时间
                    val startTime = consecutiveCalorieStart * 60
                    val endTime = (minuteData.minute + 1) * 60
                    timeRanges.add(TimeRange(startTime, endTime))

                    // 重置，继续查找下一段
                    consecutiveCalorieStart = null
                    consecutiveCalorieSum = 0L
                    lastActiveCalorieMinute = null
                }
            }
        }

        // 合并重叠的时间段
        return mergeTimeRanges(timeRanges)
    }

    /**
     * 合并重叠的时间段
     */
    private fun mergeTimeRanges(ranges: Set<TimeRange>): List<TimeRange> {
        if (ranges.isEmpty()) {
            return emptyList()
        }

        // 按开始时间排序
        val sortedRanges = ranges.sortedBy { it.start }
        val merged = mutableListOf<TimeRange>()

        var current = sortedRanges[0]

        for (i in 1 until sortedRanges.size) {
            val next = sortedRanges[i]

            // 如果当前时间段与下一个重叠或相邻，合并它们
            if (next.start <= current.end) {
                current = TimeRange(current.start, maxOf(current.end, next.end))
            } else {
                merged.add(current)
                current = next
            }
        }
        merged.add(current)

        return merged
    }

    /**
     * 时间段
     */
    data class TimeRange(
        val start: Long,  // 开始时间（秒）
        val end: Long     // 结束时间（秒）
    )

    /**
     * 每分钟的数据聚合
     */
    private data class MinuteData(
        val minute: Long,              // 分钟时间戳
        var totalStep: Long = 0L,      // 该分钟的总步数
        var totalCalorie: Long = 0L,   // 该分钟的总卡路里
        var duration: Long = 0          // 该分钟的数据时长（秒）
    )

    /**
     * 活动会话
     */
    data class ActivitySession(
        val startTime: Long,     // 开始时间（秒）
        val endTime: Long,       // 结束时间（秒）
        val stepSum: Long,       // 累计步数
        val duration: Long       // 累计时长（秒）
    )

    /**
     * 获取活动会话列表
     *
     * 规则：
     * 1. 连续走路时间超过15分钟（900秒），或者
     * 2. 连续步数超过1500步
     *
     * 注意：每个连续的时间段如果满足任意规则就算一个会话
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @return 会话列表
     */
    fun getActivitySessions(stepDataList: List<StepDataEntity>): List<ActivitySession> {
        if (stepDataList.isEmpty()) {
            return emptyList()
        }

        val sessions = mutableListOf<ActivitySession>()
        var currentActivityStart: Long? = null
        var currentStepSum = 0L
        var currentDuration = 0L
        var lastEndTime: Long? = null

        for (entity in stepDataList) {
            val entityDuration = entity.end_time - entity.start_time
            // 计算有效时长：针对长跨度数据（如戒指），如果步数不足800，有效时长为0；否则按步数/110计算
            val effectiveDuration = if (entityDuration >= 1800) {
                if (entity.step < 800) 0L else (entity.step / 110) * 60
            } else {
                entityDuration
            }

            // 判断是否是连续的活动（使用实际的时间间隔判断）
            val isConsecutive = lastEndTime == null || (entity.start_time - lastEndTime) <= 300

            if (!isConsecutive) {
                // 不连续，检查并保存之前的活动
                if (currentActivityStart != null && lastEndTime != null) {
                    if (shouldCountAsActivity(currentStepSum, currentDuration)) {
                        sessions.add(ActivitySession(
                            startTime = currentActivityStart!!,
                            endTime = lastEndTime,
                            stepSum = currentStepSum,
                            duration = currentDuration
                        ))
                    }
                }
                // 重置并开始新的活动状态
                // 只有当当前记录有有效时长时，才将其设为开始时间
                currentActivityStart = if (effectiveDuration > 0) entity.start_time else null
                currentStepSum = entity.step
                currentDuration = effectiveDuration
            } else {
                // 连续活动
                if (currentActivityStart == null && effectiveDuration > 0) {
                    // 如果之前是因为记录不活跃没设开始时间，现在遇到了活跃记录，则设为开始时间
                    currentActivityStart = entity.start_time
                }
                currentStepSum += entity.step
                currentDuration += effectiveDuration
            }

            lastEndTime = entity.end_time
        }

        // 处理最后一个活动
        if (currentActivityStart != null && lastEndTime != null) {
            if (shouldCountAsActivity(currentStepSum, currentDuration)) {
                sessions.add(ActivitySession(
                    startTime = currentActivityStart,
                    endTime = lastEndTime,
                    stepSum = currentStepSum,
                    duration = currentDuration
                ))
            }
        }

        return sessions
    }

    /**
     * 计算活动次数
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @return 活动次数
     */
    fun calculateActivityCount(stepDataList: List<StepDataEntity>): Int {
        return getActivitySessions(stepDataList).size
    }

    /**
     * 判断是否应该计入活动次数
     *
     * @param stepSum 累计步数
     * @param duration 累计时长（秒）
     * @return 是否满足活动条件
     */
    private fun shouldCountAsActivity(stepSum: Long, duration: Long): Boolean {
        // 规则1：连续走路时间超过15分钟（900秒）
        if (duration > 900) {
            return true
        }
        
        // 规则2：连续步数超过1500步
        if (stepSum > 1500) {
            return true
        }
        
        return false
    }

    fun calculateActivityScore(
        totalSteps: Long,
        totalCalories: Long,
        moderateVigorousTime: Int,
        activityCount: Int,
        targets: ActivityTargets
    ): Double {
        // 2. 计算各项达成率（取整，超过100%按100%计算）
        val caloriesRate = minOf(
            ((totalCalories.toDouble() / targets.targetCalories) * 100).toInt(),
            100
        )
        val stepsRate = minOf(
            ((totalSteps.toDouble() / targets.targetSteps) * 100).toInt(),
            100
        )
        val moderateVigorousRate = minOf(
            ((moderateVigorousTime.toDouble() / targets.targetModerateVigorousTime) * 100).toInt(),
            100
        )
        val activityCountRate = minOf(
            ((activityCount.toDouble() / targets.targetActivityCount) * 100).toInt(),
            100
        )

        // 3. 根据权重计算得分
        val caloriesScore = caloriesRate * 0.30  // 30%权重
        val stepsScore = stepsRate * 0.20        // 20%权重
        val moderateVigorousScore = moderateVigorousRate * 0.30  // 30%权重
        val activityCountScore = activityCountRate * 0.20        // 20%权重

        // 4. 计算总分
        return caloriesScore + stepsScore + moderateVigorousScore + activityCountScore
    }

    /**
     * 计算活动评分
     *
     * 评分组成：
     * - 卡路里达成率：权重30%
     * - 步数达成率：权重20%
     * - 中高强度达成率：权重30%
     * - 活动次数达成率：权重20%
     *
     * 注意：各项达成率超过100%时按100%计算
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @param targets 活动目标
     * @return 活动得分（0-100分）
     */
    fun calculateActivityScore(
        stepDataList: List<StepDataEntity>,
        targets: ActivityTargets
    ): Double {
        if (stepDataList.isEmpty()) {
            return 0.0
        }

        // 1. 计算实际值
        val totalSteps = stepDataList.sumOf { it.step }
        val totalCalories = stepDataList.sumOf { it.calories ?: 0L }
        val moderateVigorousTime = calculateModerateVigorousIntensityTime(stepDataList)
        val activityCount = calculateActivityCount(stepDataList)

        return calculateActivityScore(totalSteps, totalCalories, moderateVigorousTime, activityCount, targets)
    }

    /**
     * 计算活动评分（带详细信息）
     *
     * @param stepDataList 当天的步数数据列表（已按时间排序）
     * @param targets 活动目标
     * @return 活动得分详情
     */
    fun calculateActivityScoreDetail(
        stepDataList: List<StepDataEntity>,
        targets: ActivityTargets
    ): ActivityScoreDetail {
        if (stepDataList.isEmpty()) {
            return ActivityScoreDetail(
                totalScore = 0.0,
                caloriesRate = 0,
                stepsRate = 0,
                moderateVigorousRate = 0,
                activityCountRate = 0,
                actualCalories = 0L,
                actualSteps = 0L,
                actualModerateVigorousTime = 0,
                actualActivityCount = 0
            )
        }

        // 1. 计算实际值
        val totalSteps = stepDataList.sumOf { it.step }
        val totalCalories = stepDataList.sumOf { it.calories ?: 0L }
        val moderateVigorousTime = calculateModerateVigorousIntensityTime(stepDataList)
        val activityCount = calculateActivityCount(stepDataList)

        // 2. 计算各项达成率（取整，超过100%按100%计算）
        val caloriesRate = minOf(
            ((totalCalories.toDouble() / targets.targetCalories) * 100).toInt(),
            100
        )
        val stepsRate = minOf(
            ((totalSteps.toDouble() / targets.targetSteps) * 100).toInt(),
            100
        )
        val moderateVigorousRate = minOf(
            ((moderateVigorousTime.toDouble() / targets.targetModerateVigorousTime) * 100).toInt(),
            100
        )
        val activityCountRate = minOf(
            ((activityCount.toDouble() / targets.targetActivityCount) * 100).toInt(),
            100
        )

        // 3. 根据权重计算得分
        val caloriesScore = caloriesRate * 0.30  // 30%权重
        val stepsScore = stepsRate * 0.20        // 20%权重
        val moderateVigorousScore = moderateVigorousRate * 0.30  // 30%权重
        val activityCountScore = activityCountRate * 0.20        // 20%权重

        // 4. 计算总分
        val totalScore = caloriesScore + stepsScore + moderateVigorousScore + activityCountScore

        return ActivityScoreDetail(
            totalScore = totalScore,
            caloriesRate = caloriesRate,
            stepsRate = stepsRate,
            moderateVigorousRate = moderateVigorousRate,
            activityCountRate = activityCountRate,
            actualCalories = totalCalories,
            actualSteps = totalSteps,
            actualModerateVigorousTime = moderateVigorousTime,
            actualActivityCount = activityCount
        )
    }

    /**
     * 活动目标
     */
    data class ActivityTargets(
        val targetCalories: Long = 3000L,           // 目标卡路里（大卡）
        val targetSteps: Long = 10000L,             // 目标步数
        val targetModerateVigorousTime: Int = 1800, // 目标中高强度时间（秒，默认30分钟）
        val targetActivityCount: Int = 14           // 目标活动次数
    )

    /**
     * 活动得分详情
     */
    data class ActivityScoreDetail(
        val totalScore: Double,              // 总分（0-100）
        val caloriesRate: Int,               // 卡路里达成率（%）
        val stepsRate: Int,                  // 步数达成率（%）
        val moderateVigorousRate: Int,       // 中高强度达成率（%）
        val activityCountRate: Int,          // 活动次数达成率（%）
        val actualCalories: Long,            // 实际卡路里
        val actualSteps: Long,               // 实际步数
        val actualModerateVigorousTime: Int, // 实际中高强度时间（秒）
        val actualActivityCount: Int         // 实际活动次数
    )



    // ==================== 优化后的体征结果算法（考虑年龄和状态）====================

    /**
     * 计算心率评分（根据年龄和状态）
     *
     * @param heartRateDataList 心率数据列表
     * @param stepDataList 步数数据列表（用于判断运动状态）
     * @param userAge 用户年龄
     * @return 心率评分详情（0-60分）
     */
    fun calculateHeartRateScore(
        heartRateDataList: List<HeartRateDataEntity>,
        stepDataList: List<StepDataEntity>,
        userAge: Int
    ): HeartRateScoreDetail {
        if (heartRateDataList.isEmpty()) {
            return HeartRateScoreDetail(
                totalScore = 0.0,
                avgHeartRate = 0,
                maxHeartRate = 0,
                minHeartRate = 0,
                restingHeartRate = null,
                stateScores = emptyList(),
                dataCount = 0
            )
        }

        // 确定年龄组
        val ageGroup = when {
            userAge <= 12 -> AgeGroup.CHILD
            userAge <= 59 -> AgeGroup.ADULT
            else -> AgeGroup.SENIOR
        }

        // 按状态分类心率数据（根据步数判断运动状态）
        val stateDataMap = classifyHeartRateByState(heartRateDataList, stepDataList)

        // 计算各状态的评分
        val stateScores = mutableListOf<HeartRateStateScore>()
        var totalScore = 0.0
        var scoreCount = 0

        for ((state, dataList) in stateDataMap) {
            if (dataList.isNotEmpty()) {
                val validRates = dataList.mapNotNull { it.rate }.filter { it > 0 }
                if (validRates.isNotEmpty()) {
                    val avgRate = validRates.average().toInt()
                    val score = calculateHeartRateScoreByState(avgRate, ageGroup, state)
                    stateScores.add(HeartRateStateScore(state, avgRate, score, validRates.size))
                    totalScore += score
                    scoreCount++
                }
            }
        }

        // 计算平均评分
        val avgScore = if (scoreCount > 0) totalScore / scoreCount else 0.0

        // 计算统计值
        val validHeartRates = heartRateDataList.mapNotNull { it.rate }.filter { it > 0 }
        val avgHeartRate = if (validHeartRates.isNotEmpty()) validHeartRates.average().toInt() else 0
        val maxHeartRate = validHeartRates.maxOrNull()?.toInt() ?: 0
        val minHeartRate = validHeartRates.minOrNull()?.toInt() ?: 0
        val restingHeartRate = heartRateDataList.mapNotNull {
            it.resting_heart_rate_v3 ?: it.resting_heart_rate
        }.filter { it > 0 }.lastOrNull()?.toInt()

        return HeartRateScoreDetail(
            totalScore = avgScore,
            avgHeartRate = avgHeartRate,
            maxHeartRate = maxHeartRate,
            minHeartRate = minHeartRate,
            restingHeartRate = restingHeartRate,
            stateScores = stateScores,
            dataCount = validHeartRates.size
        )
    }

    /**
     * 计算血氧评分（根据状态和海拔）
     *
     * @param oxygenDataList 血氧数据列表
     * @param stepDataList 步数数据列表（用于判断运动状态）
     * @param altitude 海拔高度（米），默认0
     * @return 血氧评分详情（0-40分）
     */
    fun calculateOxygenScore(
        oxygenDataList: List<OxygenDataEntity>,
        stepDataList: List<StepDataEntity>,
        altitude: Int = 0
    ): OxygenScoreDetail {
        if (oxygenDataList.isEmpty()) {
            return OxygenScoreDetail(
                totalScore = 0.0,
                avgOxygen = 0,
                maxOxygen = 0,
                minOxygen = 0,
                stateScores = emptyList(),
                dataCount = 0
            )
        }

        // 按状态分类血氧数据（根据步数判断运动状态）
        val stateDataMap = classifyOxygenByState(oxygenDataList, stepDataList)

        // 计算各状态的评分
        val stateScores = mutableListOf<OxygenStateScore>()
        var totalScore = 0.0
        var scoreCount = 0

        for ((state, dataList) in stateDataMap) {
            if (dataList.isNotEmpty()) {
                val validValues = dataList.map { it.value }.filter { it in 70..100 }
                if (validValues.isNotEmpty()) {
                    val avgOxygen = validValues.average().toInt()
                    val score = calculateOxygenScoreByState(avgOxygen, state, altitude)
                    stateScores.add(OxygenStateScore(state, avgOxygen, score, validValues.size))
                    totalScore += score
                    scoreCount++
                }
            }
        }

        // 计算平均评分
        val avgScore = if (scoreCount > 0) totalScore / scoreCount else 0.0

        // 计算统计值
        val validOxygenValues = oxygenDataList.map { it.value }.filter { it in 70..100 }
        val avgOxygen = if (validOxygenValues.isNotEmpty()) validOxygenValues.average().toInt() else 0
        val maxOxygen = validOxygenValues.maxOrNull()?.toInt() ?: 0
        val minOxygen = validOxygenValues.minOrNull()?.toInt() ?: 0

        return OxygenScoreDetail(
            totalScore = avgScore,
            avgOxygen = avgOxygen,
            maxOxygen = maxOxygen,
            minOxygen = minOxygen,
            stateScores = stateScores,
            dataCount = validOxygenValues.size
        )
    }

    /**
     * 计算综合体征评分（优化版）
     *
     * @param heartRateDataList 心率数据列表
     * @param oxygenDataList 血氧数据列表
     * @param stepDataList 步数数据列表（用于判断运动状态）
     * @param userAge 用户年龄
     * @param altitude 海拔高度（米），默认0
     * @return 综合体征评分结果（0-100分）
     */
    fun calculateVitalSignsScore(
        heartRateDataList: List<HeartRateDataEntity>,
        oxygenDataList: List<OxygenDataEntity>,
        stepDataList: List<StepDataEntity>,
        userAge: Int,
        altitude: Int = 0
    ): VitalSignsScoreResult {
        val heartRateScore = calculateHeartRateScore(heartRateDataList, stepDataList, userAge)
        val oxygenScore = calculateOxygenScore(oxygenDataList, stepDataList, altitude)

        // 总分 = 心率评分（60分）+ 血氧评分（40分）
        val totalScore = heartRateScore.totalScore + oxygenScore.totalScore

        // 评估整体健康水平
        val overallHealthLevel = when {
            totalScore >= 85 -> OverallHealthLevel.EXCELLENT  // 优秀：≥85分
            totalScore >= 70 -> OverallHealthLevel.GOOD       // 良好：70-84分
            totalScore >= 50 -> OverallHealthLevel.FAIR       // 一般：50-69分
            totalScore > 0 -> OverallHealthLevel.POOR         // 较差：1-49分
            else -> OverallHealthLevel.NO_DATA                // 无数据
        }

        return VitalSignsScoreResult(
            totalScore = totalScore,
            heartRateScore = heartRateScore,
            oxygenScore = oxygenScore,
            overallHealthLevel = overallHealthLevel
        )
    }

    /**
     * 按状态分类心率数据
     */
    private fun classifyHeartRateByState(
        dataList: List<HeartRateDataEntity>,
        stepDataList: List<StepDataEntity>
    ): Map<VitalSignState, List<HeartRateDataEntity>> {
        // 构建步数时间映射表（分钟级别）
        val stepMinuteMap = buildStepMinuteMap(stepDataList)
        
        return dataList.groupBy { entity ->
            determineVitalSignState(entity.time, stepMinuteMap)
        }
    }

    /**
     * 按状态分类血氧数据
     */
    private fun classifyOxygenByState(
        dataList: List<OxygenDataEntity>,
        stepDataList: List<StepDataEntity>
    ): Map<VitalSignState, List<OxygenDataEntity>> {
        // 构建步数时间映射表（分钟级别）
        val stepMinuteMap = buildStepMinuteMap(stepDataList)
        
        return dataList.groupBy { entity ->
            determineVitalSignState(entity.time, stepMinuteMap)
        }
    }

    /**
     * 构建步数时间映射表（每分钟步数）
     * 
     * @param stepDataList 步数数据列表
     * @return 映射表：分钟时间戳 -> 该分钟的步数
     */
    private fun buildStepMinuteMap(stepDataList: List<StepDataEntity>): Map<Long, Long> {
        val stepMinuteMap = mutableMapOf<Long, Long>()
        
        for (entity in stepDataList) {
            val startMinute = entity.start_time / 60
            val endMinute = entity.end_time / 60
            val duration = entity.end_time - entity.start_time
            
            if (duration <= 0) continue
            
            // 计算每分钟步数
            val stepsPerSecond = entity.step.toDouble() / duration
            
            if (startMinute == endMinute) {
                // 同一分钟内
                val currentSteps = stepMinuteMap.getOrDefault(startMinute, 0L)
                stepMinuteMap[startMinute] = currentSteps + entity.step
            } else {
                // 跨分钟，按时长比例分配
                // 第一分钟
                val firstMinuteDuration = ((startMinute + 1) * 60) - entity.start_time
                val firstMinuteSteps = (stepsPerSecond * firstMinuteDuration).toLong()
                stepMinuteMap[startMinute] = stepMinuteMap.getOrDefault(startMinute, 0L) + firstMinuteSteps
                
                // 中间完整分钟
                for (minute in (startMinute + 1) until endMinute) {
                    val minuteSteps = (stepsPerSecond * 60).toLong()
                    stepMinuteMap[minute] = stepMinuteMap.getOrDefault(minute, 0L) + minuteSteps
                }
                
                // 最后一分钟
                val lastMinuteDuration = entity.end_time - (endMinute * 60)
                val lastMinuteSteps = (stepsPerSecond * lastMinuteDuration).toLong()
                stepMinuteMap[endMinute] = stepMinuteMap.getOrDefault(endMinute, 0L) + lastMinuteSteps
            }
        }
        
        return stepMinuteMap
    }

    /**
     * 判断体征数据的状态（根据步数判断运动状态）
     *
     * @param timestamp 数据时间戳（秒）
     * @param stepMinuteMap 步数分钟映射表
     * @return 体征状态
     */
    private fun determineVitalSignState(
        timestamp: Long,
        stepMinuteMap: Map<Long, Long>
    ): VitalSignState {
        val currentMinute = timestamp / 60
        val calendar = java.util.Calendar.getInstance().apply {
            timeInMillis = timestamp * 1000
        }
        val hour = calendar.get(java.util.Calendar.HOUR_OF_DAY)
        
        // 获取当前分钟的步数
        val currentSteps = stepMinuteMap.getOrDefault(currentMinute, 0L)
        
        // 判断运动状态：每分钟步数 >= 110步视为运动
        if (currentSteps >= 110) {
            return VitalSignState.EXERCISE_IMMEDIATE  // 运动后即刻
        }
        
        // 检查过去10分钟内是否有运动
        // 向前查找10分钟
        for (i in 1..10) {
            val checkMinute = currentMinute - i
            val steps = stepMinuteMap.getOrDefault(checkMinute, 0L)
            if (steps >= 110) {
                // 找到了运动，判断距离现在的时间
                val minutesSinceExercise = i
                return if (minutesSinceExercise <= 10) {
                    VitalSignState.EXERCISE_AFTER_10MIN  // 运动后10分钟内
                } else {
                    break  // 超过10分钟，按静息状态处理
                }
            }
        }
        
        // 没有运动，根据时间判断静息状态
        return when {
            // 静息-夜晚（22:00-6:00）
            hour >= 22 || hour < 6 -> VitalSignState.RESTING_NIGHT
            // 静息-早晨/下午（6:00-22:00）
            else -> VitalSignState.RESTING_DAY
        }
    }

    /**
     * 根据状态计算心率评分
     */
    private fun calculateHeartRateScoreByState(
        heartRate: Int,
        ageGroup: AgeGroup,
        state: VitalSignState
    ): Double {
        val ranges = getHeartRateRanges(ageGroup, state)

        return when {
            // 理想范围：60分
            heartRate in ranges.idealRange -> 60.0
            // 可接受范围：45分
            ranges.acceptableRanges.any { heartRate in it } -> 45.0
            // 不正常范围：25分
            else -> 25.0
        }
    }

    /**
     * 根据状态计算血氧评分
     */
    private fun calculateOxygenScoreByState(
        oxygen: Int,
        state: VitalSignState,
        altitude: Int
    ): Double {
        // 根据表格确定阈值
        val threshold = when {
            altitude > 2500 -> 92  // 大于2500米海拔
            state == VitalSignState.EXERCISE_IMMEDIATE -> 93  // 运动后即刻
            else -> 95  // 静息-夜晚、静息-早晨/下午、运动后10分钟
        }

        return if (oxygen >= threshold) 40.0 else 20.0
    }

    /**
     * 获取心率范围（根据年龄组和状态）
     */
    private fun getHeartRateRanges(ageGroup: AgeGroup, state: VitalSignState): HeartRateRanges {
        return when (ageGroup) {
            AgeGroup.CHILD -> when (state) {
                VitalSignState.RESTING_NIGHT -> HeartRateRanges(
                    idealRange = 70..100,
                    acceptableRanges = listOf(55..69, 101..125)
                )
                VitalSignState.RESTING_DAY -> HeartRateRanges(
                    idealRange = 80..110,
                    acceptableRanges = listOf(70..79, 111..130)
                )
                VitalSignState.EXERCISE_IMMEDIATE -> HeartRateRanges(
                    idealRange = 110..140,
                    acceptableRanges = listOf(90..109, 141..160)
                )
                VitalSignState.EXERCISE_AFTER_10MIN -> HeartRateRanges(
                    idealRange = 85..115,
                    acceptableRanges = listOf(75..84, 116..135)
                )
            }
            AgeGroup.ADULT -> when (state) {
                VitalSignState.RESTING_NIGHT -> HeartRateRanges(
                    idealRange = 55..70,
                    acceptableRanges = listOf(50..54, 71..85)
                )
                VitalSignState.RESTING_DAY -> HeartRateRanges(
                    idealRange = 60..85,
                    acceptableRanges = listOf(55..59, 86..100)
                )
                VitalSignState.EXERCISE_IMMEDIATE -> HeartRateRanges(
                    idealRange = 100..130,
                    acceptableRanges = listOf(85..99, 131..150)
                )
                VitalSignState.EXERCISE_AFTER_10MIN -> HeartRateRanges(
                    idealRange = 70..95,
                    acceptableRanges = listOf(65..69, 96..110)
                )
            }
            AgeGroup.SENIOR -> when (state) {
                VitalSignState.RESTING_NIGHT -> HeartRateRanges(
                    idealRange = 60..75,
                    acceptableRanges = listOf(55..59, 76..90)
                )
                VitalSignState.RESTING_DAY -> HeartRateRanges(
                    idealRange = 60..90,
                    acceptableRanges = listOf(55..59, 91..105)
                )
                VitalSignState.EXERCISE_IMMEDIATE -> HeartRateRanges(
                    idealRange = 90..115,
                    acceptableRanges = listOf(80..89, 116..130)
                )
                VitalSignState.EXERCISE_AFTER_10MIN -> HeartRateRanges(
                    idealRange = 70..100,
                    acceptableRanges = listOf(65..69, 101..115)
                )
            }
        }
    }

    /**
     * 年龄组
     */
    enum class AgeGroup {
        CHILD,      // 幼年（0-12岁）
        ADULT,      // 成年幼年（13-59岁）
        SENIOR      // 老年（60+岁）
    }

    /**
     * 体征状态
     */
    enum class VitalSignState {
        RESTING_NIGHT,          // 静息-夜晚
        RESTING_DAY,            // 静息-早晨/下午
        EXERCISE_IMMEDIATE,     // 运动后即刻
        EXERCISE_AFTER_10MIN    // 运动后10分钟
    }

    /**
     * 心率范围
     */
    data class HeartRateRanges(
        val idealRange: IntRange,              // 理想范围（60分）
        val acceptableRanges: List<IntRange>   // 可接受范围（45分）
    )

    /**
     * 心率评分详情
     */
    data class HeartRateScoreDetail(
        val totalScore: Double,                       // 总评分（0-60分）
        val avgHeartRate: Int,                        // 平均心率（BPM）
        val maxHeartRate: Int,                        // 最高心率（BPM）
        val minHeartRate: Int,                        // 最低心率（BPM）
        val restingHeartRate: Int?,                   // 静息心率（BPM）
        val stateScores: List<HeartRateStateScore>,   // 各状态评分详情
        val dataCount: Int                            // 数据点数量
    )

    /**
     * 血氧评分详情
     */
    data class OxygenScoreDetail(
        val totalScore: Double,                     // 总评分（0-40分）
        val avgOxygen: Int,                         // 平均血氧（%）
        val maxOxygen: Int,                         // 最高血氧（%）
        val minOxygen: Int,                         // 最低血氧（%）
        val stateScores: List<OxygenStateScore>,    // 各状态评分详情
        val dataCount: Int                          // 数据点数量
    )

    /**
     * 综合体征评分结果
     */
    data class VitalSignsScoreResult(
        val totalScore: Double,                     // 总评分（0-100分）
        val heartRateScore: HeartRateScoreDetail,   // 心率评分详情
        val oxygenScore: OxygenScoreDetail,         // 血氧评分详情
        val overallHealthLevel: OverallHealthLevel  // 整体健康水平
    )

    /**
     * 心率状态评分
     */
    data class HeartRateStateScore(
        val state: VitalSignState,  // 状态
        val avgRate: Int,           // 平均心率（BPM）
        val score: Double,          // 评分（0-60分）
        val dataCount: Int          // 该状态数据点数量
    )

    /**
     * 血氧状态评分
     */
    data class OxygenStateScore(
        val state: VitalSignState,  // 状态
        val avgOxygen: Int,         // 平均血氧（%）
        val score: Double,          // 评分（0-40分）
        val dataCount: Int          // 该状态数据点数量
    )

    /**
     * 整体健康水平
     */
    enum class OverallHealthLevel {
        EXCELLENT,  // 优秀
        GOOD,       // 良好
        FAIR,       // 一般
        POOR,       // 较差
        NO_DATA     // 无数据
    }

    // ==================== 压力评分算法 ====================

    /**
     * 计算压力评分
     *
     * 评分标准：
     * - 优秀（90-100分）：平均压力<25，高压力时段<5%
     * - 良好（70-89分）：平均压力25-50，高压力时段5-15%
     * - 一般（50-69分）：平均压力50-75，高压力时段15-30%
     * - 较差（<50分）：平均压力>75，高压力时段>30%
     *
     * @param stressDataList 压力数据列表
     * @return 压力评分详情（0-100分）
     */
    fun calculateStressScore(stressDataList: List<StressDataEntity>): StressScoreDetail {
        if (stressDataList.isEmpty()) {
            return StressScoreDetail(
                totalScore = 0.0,
                avgStress = 0,
                maxStress = 0,
                minStress = 0,
                highStressRate = 0.0,
                stressLevel = StressLevel.NO_DATA,
                dataCount = 0
            )
        }

        // 收集所有有效的压力值（有效范围：0-100）
        val validStressValues = stressDataList.map { it.value }.filter { it in 1..100 }

        if (validStressValues.isEmpty()) {
            return StressScoreDetail(
                totalScore = 0.0,
                avgStress = 0,
                maxStress = 0,
                minStress = 0,
                highStressRate = 0.0,
                stressLevel = StressLevel.NO_DATA,
                dataCount = 0
            )
        }

        // 计算统计值
        val avgStress = validStressValues.average().toInt()
        val maxStress = validStressValues.maxOrNull()?.toInt() ?: 0
        val minStress = validStressValues.minOrNull()?.toInt() ?: 0

        // 统计高压力时段（压力值>75）
        val highStressCount = validStressValues.count { it > 75 }
        val highStressRate = highStressCount.toDouble() / validStressValues.size

        // 计算评分
        val score = calculateStressScoreValue(avgStress, highStressRate, validStressValues)

        // 评估压力水平
        val stressLevel = evaluateStressLevel(avgStress, highStressRate, score)

        return StressScoreDetail(
            totalScore = score,
            avgStress = avgStress,
            maxStress = maxStress,
            minStress = minStress,
            highStressRate = highStressRate,
            stressLevel = stressLevel,
            dataCount = validStressValues.size
        )
    }

    /**
     * 计算压力评分值
     */
    private fun calculateStressScoreValue(
        avgStress: Int,
        highStressRate: Double,
        stressValues: List<Long>
    ): Double {
        var score = 100.0

        // 1. 基于平均压力值扣分（权重60%）
        val avgStressScore = when {
            avgStress < 25 -> 60.0  // 优秀：不扣分
            avgStress < 50 -> 60.0 - (avgStress - 25) * 0.8  // 良好：扣0-20分
            avgStress < 75 -> 40.0 - (avgStress - 50) * 0.8  // 一般：扣20-40分
            else -> 20.0 - (avgStress - 75).coerceAtMost(25) * 0.8  // 较差：扣40-60分
        }

        // 2. 基于高压力时段占比扣分（权重40%）
        val highStressScore = when {
            highStressRate < 0.05 -> 40.0  // 优秀：<5%
            highStressRate < 0.15 -> 40.0 - (highStressRate - 0.05) * 300  // 良好：5-15%
            highStressRate < 0.30 -> 30.0 - (highStressRate - 0.15) * 133  // 一般：15-30%
            else -> 10.0 - (highStressRate - 0.30).coerceAtMost(0.3) * 33  // 较差：>30%
        }

        score = avgStressScore + highStressScore

        // 3. 奖励机制：如果压力值变化小（稳定），额外加分
        if (stressValues.size > 1) {
            val stdDev = calculateStandardDeviation(stressValues)
            if (stdDev < 10) {
                score = (score + 5).coerceAtMost(100.0)  // 压力稳定，加5分
            }
        }

        return score.coerceIn(0.0, 100.0)
    }

    /**
     * 评估压力水平
     */
    private fun evaluateStressLevel(
        avgStress: Int,
        highStressRate: Double,
        score: Double
    ): StressLevel {
        return when {
            score >= 90 -> StressLevel.EXCELLENT  // 优秀
            score >= 70 -> StressLevel.GOOD       // 良好
            score >= 50 -> StressLevel.FAIR       // 一般
            else -> StressLevel.POOR              // 较差
        }
    }

    /**
     * 计算标准差（用于评估压力波动）
     */
    private fun calculateStandardDeviation(values: List<Long>): Double {
        if (values.isEmpty()) return 0.0
        
        val mean = values.average()
        val variance = values.map { (it - mean) * (it - mean) }.average()
        return kotlin.math.sqrt(variance)
    }

    /**
     * 压力评分详情
     */
    data class StressScoreDetail(
        val totalScore: Double,         // 总评分（0-100分）
        val avgStress: Int,             // 平均压力值（0-100）
        val maxStress: Int,             // 最高压力值（0-100）
        val minStress: Int,             // 最低压力值（0-100）
        val highStressRate: Double,     // 高压力时段占比（0-1）
        val stressLevel: StressLevel,   // 压力水平
        val dataCount: Int              // 数据点数量
    )

    /**
     * 压力水平
     */
    enum class StressLevel {
        EXCELLENT,  // 优秀（放松）
        GOOD,       // 良好（正常）
        FAIR,       // 一般（中等压力）
        POOR,       // 较差（高压力）
        NO_DATA     // 无数据
    }


}

/**
 * 生日字符串转换为年龄的扩展函数
 *
 * @receiver 生日字符串，格式：yyyy-MM-dd（例如：2026-02-20）
 * @return 年龄（整数），如果解析失败返回 0
 *
 * @example
 * val birthday = "1990-05-15"
 * val age = birthday.toAge() // 返回 34（假设当前年份为2024年）
 */
fun String.toAge(): Int {
    return try {
        // 解析生日字符串
        val dateFormat = SimpleDateFormat("yyyy-MM-dd", Locale.getDefault())
        val birthDate = dateFormat.parse(this) ?: return 0
        
        // 获取生日的日历对象
        val birthCalendar = Calendar.getInstance().apply {
            time = birthDate
        }
        
        // 获取当前日期的日历对象
        val currentCalendar = Calendar.getInstance()
        
        // 计算年龄
        var age = currentCalendar.get(Calendar.YEAR) - birthCalendar.get(Calendar.YEAR)
        
        // 检查是否还没过生日
        // 如果当前月份小于出生月份，或者月份相同但当前日期小于出生日期
        if (currentCalendar.get(Calendar.MONTH) < birthCalendar.get(Calendar.MONTH) ||
            (currentCalendar.get(Calendar.MONTH) == birthCalendar.get(Calendar.MONTH) &&
             currentCalendar.get(Calendar.DAY_OF_MONTH) < birthCalendar.get(Calendar.DAY_OF_MONTH))) {
            age--
        }
        
        // 确保年龄不为负数
        age.coerceAtLeast(0)
    } catch (e: Exception) {
        // 解析失败返回 0
        0
    }
}